//! Speed test de download (RN08a, D-061). A URL chega pronta: quem decide o destino é
//! `comandos.rs`, nunca a tela. Só lê o corpo da resposta e conta os bytes; nada é gravado.

use reqwest::{redirect::Policy, Client};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use tokio::time::{timeout, timeout_at};

#[derive(Debug, Clone, PartialEq)]
pub enum Medicao {
    Concluida {
        bytes: u64,
        /// Do primeiro byte até o fim da leitura: a conexão e o handshake não entram
        segundos: f64,
        /// Chegou ao teto de bytes antes do prazo: a velocidade real é pelo menos esta
        acima_de: bool,
    },
    /// Sem rede, tempo esgotado na conexão, resposta HTTP de erro ou corte no meio
    Indisponivel,
    Cancelada,
}

/// Megabits por segundo (decimal, como o resto da tela). `None` sem tempo ou com tempo inválido
pub fn calcular_mbps(bytes: u64, segundos: f64) -> Option<f64> {
    if !segundos.is_finite() || segundos <= 0.0 {
        return None;
    }
    Some(bytes as f64 * 8.0 / segundos / 1_000_000.0)
}

async fn baixar(url: &str, teto_bytes: u64, prazo_conexao: Duration, prazo_leitura: Duration) -> Medicao {
    // Sem seguir redirecionamento: o destino fica sendo só o fixado no Rust
    let Ok(cliente) = Client::builder().redirect(Policy::none()).build() else {
        return Medicao::Indisponivel;
    };
    let Ok(Ok(mut resposta)) = timeout(prazo_conexao, cliente.get(url).send()).await else {
        return Medicao::Indisponivel;
    };
    if !resposta.status().is_success() {
        return Medicao::Indisponivel;
    }

    // PREMISSA: o relógio começa após os cabeçalhos; com respostas minúsculas o Mbps sai
    // inflado, o que é irrelevante com o teto de 100 MB.
    let inicio = Instant::now();
    let limite = tokio::time::Instant::now() + prazo_leitura;
    let mut bytes: u64 = 0;
    let mut acima_de = false;
    loop {
        match timeout_at(limite, resposta.chunk()).await {
            Err(_) => break, // prazo esgotado: vale o que chegou até aqui
            Ok(Ok(Some(bloco))) => {
                bytes += bloco.len() as u64;
                if bytes >= teto_bytes {
                    acima_de = true;
                    break;
                }
            }
            Ok(Ok(None)) => break,
            Ok(Err(_)) => return Medicao::Indisponivel,
        }
    }
    if bytes == 0 {
        return Medicao::Indisponivel;
    }
    Medicao::Concluida { bytes, segundos: inicio.elapsed().as_secs_f64(), acima_de }
}

/// `cancelar` interrompe a qualquer momento, inclusive esperando a conexão
pub async fn medir(url: &str, teto_bytes: u64, prazo_conexao: Duration, prazo_leitura: Duration, cancelar: &Notify) -> Medicao {
    tokio::select! {
        m = baixar(url, teto_bytes, prazo_conexao, prazo_leitura) => m,
        _ = cancelar.notified() => Medicao::Cancelada,
    }
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Servidor HTTP local de teste (nunca a internet). Responde `cabecalho` + `corpo` e, com
    /// `segurar`, deixa a conexão aberta sem mandar o resto.
    pub(crate) async fn servidor(cabecalho: String, corpo: Vec<u8>, segurar: bool) -> String {
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = ouvinte.accept().await else { return };
                let (cabecalho, corpo) = (cabecalho.clone(), corpo.clone());
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    let _ = s.read(&mut buf).await;
                    if cabecalho.is_empty() {
                        tokio::time::sleep(Duration::from_secs(30)).await; // nunca responde
                        return;
                    }
                    let _ = s.write_all(cabecalho.as_bytes()).await;
                    let _ = s.write_all(&corpo).await;
                    let _ = s.flush().await;
                    if segurar {
                        tokio::time::sleep(Duration::from_secs(30)).await;
                    }
                });
            }
        });
        format!("http://127.0.0.1:{porta}/")
    }

    pub(crate) fn ok(tamanho_declarado: usize) -> String {
        format!("HTTP/1.1 200 OK\r\nContent-Length: {tamanho_declarado}\r\n\r\n")
    }

    const MEIO_SEGUNDO: Duration = Duration::from_millis(500);
    const DOIS_S: Duration = Duration::from_secs(2);

    async fn rodar(url: &str, teto: u64, leitura: Duration) -> Medicao {
        medir(url, teto, DOIS_S, leitura, &Notify::new()).await
    }

    #[test]
    fn mbps_caso_normal_e_limites() {
        // 12,5 MB em 1 s = 100 Mbps
        assert_eq!(calcular_mbps(12_500_000, 1.0), Some(100.0));
        assert_eq!(calcular_mbps(1_000_000, 2.0), Some(4.0));
        assert_eq!(calcular_mbps(0, 5.0), Some(0.0));
    }

    #[test]
    fn mbps_recusa_tempo_invalido() {
        assert_eq!(calcular_mbps(1000, 0.0), None);
        assert_eq!(calcular_mbps(1000, -1.0), None);
        assert_eq!(calcular_mbps(1000, f64::NAN), None);
        assert_eq!(calcular_mbps(1000, f64::INFINITY), None);
    }

    #[tokio::test]
    async fn corpo_inteiro_abaixo_do_teto_conta_os_bytes_e_nao_e_acima_de() {
        let url = servidor(ok(5000), vec![7; 5000], false).await;
        match rodar(&url, 1_000_000, DOIS_S).await {
            Medicao::Concluida { bytes, segundos, acima_de } => {
                assert_eq!(bytes, 5000);
                assert!(segundos > 0.0);
                assert!(!acima_de);
            }
            outro => panic!("esperava Concluida, veio {outro:?}"),
        }
    }

    #[tokio::test]
    async fn chegar_ao_teto_antes_do_prazo_marca_acima_de_e_para_de_ler() {
        // Declara muito mais que o teto e segura a conexão: só termina porque o teto foi atingido
        let url = servidor(ok(10_000_000), vec![1; 20_000], true).await;
        match rodar(&url, 10_000, Duration::from_secs(10)).await {
            Medicao::Concluida { bytes, acima_de, .. } => {
                assert!(acima_de);
                assert!(bytes >= 10_000);
            }
            outro => panic!("esperava Concluida, veio {outro:?}"),
        }
    }

    #[tokio::test]
    async fn prazo_esgotado_vale_o_que_chegou_e_nao_e_acima_de() {
        let url = servidor(ok(10_000_000), vec![1; 3000], true).await;
        let antes = Instant::now();
        match rodar(&url, 1_000_000, MEIO_SEGUNDO).await {
            Medicao::Concluida { bytes, segundos, acima_de } => {
                assert_eq!(bytes, 3000);
                assert!(!acima_de);
                assert!(segundos >= 0.4, "o tempo medido é o do prazo, não zero: {segundos}");
            }
            outro => panic!("esperava Concluida, veio {outro:?}"),
        }
        assert!(antes.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn erros_http_e_redirecionamento_sao_indisponivel() {
        for linha in ["403 Forbidden", "429 Too Many Requests", "500 Internal Server Error", "503 Service Unavailable"] {
            let url = servidor(format!("HTTP/1.1 {linha}\r\nContent-Length: 0\r\n\r\n"), vec![], false).await;
            assert_eq!(rodar(&url, 1_000_000, DOIS_S).await, Medicao::Indisponivel, "{linha}");
        }
        // Redirecionamento não é seguido: o destino não muda
        // O destino do 302 é um servidor vivo que daria 200 com corpo: seguindo o redirecionamento
        // o resultado seria Concluida, então só `Policy::none()` faz esta asserção passar.
        let destino = servidor(ok(4000), vec![0; 4000], false).await;
        let url = servidor(format!("HTTP/1.1 302 Found\r\nLocation: {destino}\r\nContent-Length: 0\r\n\r\n"), vec![], false).await;
        assert_eq!(rodar(&url, 1_000_000, DOIS_S).await, Medicao::Indisponivel);
    }

    #[tokio::test]
    async fn corpo_vazio_e_conexao_cortada_no_meio_sao_indisponivel() {
        let vazio = servidor(ok(0), vec![], false).await;
        assert_eq!(rodar(&vazio, 1_000_000, DOIS_S).await, Medicao::Indisponivel);
        // Declara 10000 e fecha com 100: o reqwest acusa erro no corpo
        let cortado = servidor(ok(10_000), vec![1; 100], false).await;
        assert_eq!(rodar(&cortado, 1_000_000, DOIS_S).await, Medicao::Indisponivel);
    }

    #[tokio::test]
    async fn sem_servidor_e_sem_resposta_na_conexao_sao_indisponivel() {
        // Porta que ninguém escuta
        assert_eq!(rodar("http://127.0.0.1:1/", 1000, DOIS_S).await, Medicao::Indisponivel);
        let mudo = servidor(String::new(), vec![], false).await;
        let r = medir(&mudo, 1000, Duration::from_millis(200), DOIS_S, &Notify::new()).await;
        assert_eq!(r, Medicao::Indisponivel);
    }

    #[tokio::test]
    async fn cancelar_responde_na_hora_mesmo_esperando_o_servidor() {
        let mudo = servidor(String::new(), vec![], false).await;
        let cancelar = Notify::new();
        cancelar.notify_one();
        let antes = Instant::now();
        let r = medir(&mudo, 1000, Duration::from_secs(10), Duration::from_secs(10), &cancelar).await;
        assert_eq!(r, Medicao::Cancelada);
        assert!(antes.elapsed() < Duration::from_secs(1));
    }
}
