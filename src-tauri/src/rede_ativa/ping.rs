//! Medição de latência por conexão TCP (não ICMP, RN08a). O endereço chega pronto: quem decide o
//! destino é `comandos.rs`, nunca a tela.

use super::regras::{resumir, Resumo};
use std::net::ToSocketAddrs;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio::time::timeout;

#[derive(Debug, Clone, PartialEq)]
pub enum Medicao {
    Concluida(Resumo),
    /// Nenhuma amostra respondeu (rede, VPN, proxy ou firewall)
    SemResposta(Resumo),
    Cancelada,
}

/// Uma conexão TCP: tempo até o handshake terminar, ou `None` se estourou o prazo ou falhou
async fn uma_amostra(endereco: std::net::SocketAddr, prazo: Duration) -> Option<f64> {
    let inicio = Instant::now();
    match timeout(prazo, TcpStream::connect(endereco)).await {
        Ok(Ok(_conexao)) => Some(inicio.elapsed().as_secs_f64() * 1000.0),
        _ => None,
    }
}

/// Resolve o nome uma vez (fora da medição, para o DNS não entrar na latência) e faz `amostras`
/// conexões em sequência. `cancelar` interrompe a qualquer momento.
pub async fn medir(destino: &str, amostras: usize, prazo: Duration, cancelar: &Notify) -> Medicao {
    let corrida = async {
        let destino = destino.to_string();
        // A resolução bloqueia a thread: vai para a fila própria de bloqueantes
        let enderecos = timeout(prazo, tokio::task::spawn_blocking(move || destino.to_socket_addrs().map(|i| i.collect::<Vec<_>>())))
            .await;
        let Some(endereco) = enderecos.ok().and_then(|r| r.ok()).and_then(|r| r.ok()).and_then(|v| v.into_iter().next()) else {
            return resumir(&vec![None; amostras]);
        };
        let mut medidas = Vec::with_capacity(amostras);
        for _ in 0..amostras {
            medidas.push(uma_amostra(endereco, prazo).await);
        }
        resumir(&medidas)
    };

    tokio::select! {
        resumo = corrida => {
            if resumo.respondidas == 0 { Medicao::SemResposta(resumo) } else { Medicao::Concluida(resumo) }
        }
        _ = cancelar.notified() => Medicao::Cancelada,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::Arc;
    use tokio::net::TcpListener;

    const PRAZO: Duration = Duration::from_secs(2);

    #[tokio::test]
    async fn mede_contra_um_servidor_local_sem_rede_real() {
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let _ = ouvinte.accept().await;
            }
        });
        let r = medir(&format!("127.0.0.1:{porta}"), 5, PRAZO, &Notify::new()).await;
        let Medicao::Concluida(resumo) = r else { panic!("esperava Concluida, veio {r:?}") };
        assert_eq!((resumo.amostras, resumo.respondidas, resumo.perda_pct), (5, 5, 0.0));
        assert!(resumo.mediana_ms.is_some() && resumo.jitter_ms.is_some());
    }

    #[tokio::test]
    async fn porta_fechada_vira_sem_resposta() {
        // Abre e fecha para obter uma porta que ninguém ouve
        let porta = {
            let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
            l.local_addr().unwrap().port()
        };
        let r = medir(&format!("127.0.0.1:{porta}"), 3, PRAZO, &Notify::new()).await;
        let Medicao::SemResposta(resumo) = r else { panic!("esperava SemResposta, veio {r:?}") };
        assert_eq!((resumo.perda_pct, resumo.mediana_ms), (100.0, None));
    }

    #[tokio::test]
    async fn destino_invalido_vira_sem_resposta() {
        let r = medir("isto-nao-e-um-endereco", 2, PRAZO, &Notify::new()).await;
        assert!(matches!(r, Medicao::SemResposta(_)));
    }

    #[tokio::test]
    async fn cancelar_interrompe_a_medicao() {
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let _ = ouvinte.accept().await;
            }
        });
        let aviso = Arc::new(Notify::new());
        // notify_one guarda a licença: vale mesmo se a medição ainda não esperava
        aviso.notify_one();
        let r = medir(&format!("127.0.0.1:{porta}"), 1_000_000, PRAZO, &aviso).await;
        assert_eq!(r, Medicao::Cancelada);
    }
}
