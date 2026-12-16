//! Commands do ping (RN08, RN08a). A tela só passa o aval de consentimento: destino, número de
//! amostras e prazo são fixos aqui. Um teste por vez; o resultado não é guardado em lugar nenhum.

use super::ping::{medir, Medicao};
use super::regras::Resumo;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::State;
use tokio::sync::Notify;

/// Fixo no código (RN08a): nunca vem da tela
const DESTINO: &str = "speed.cloudflare.com:443";
const AMOSTRAS: usize = 10;
/// PREMISSA: 3 s por amostra; passado isso a amostra conta como perdida (30 s no pior caso)
const PRAZO_AMOSTRA: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct EstadoRedeAtiva {
    /// `Some` = há um teste em andamento; guarda o aviso de cancelamento dele
    em_andamento: Mutex<Option<Arc<Notify>>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum ResultadoPing {
    Concluido { resumo: Resumo },
    SemResposta { resumo: Resumo },
    Cancelado,
}

/// Marca "em andamento" no mesmo lock em que verifica (sem await entre os dois) e desmarca ao sair,
/// inclusive por erro ou cancelamento
struct Vaga<'a> {
    estado: &'a EstadoRedeAtiva,
    aviso: Arc<Notify>,
}

impl<'a> Vaga<'a> {
    fn pegar(estado: &'a EstadoRedeAtiva) -> Result<Self, String> {
        let mut atual = estado.em_andamento.lock().unwrap_or_else(|e| e.into_inner());
        if atual.is_some() {
            return Err("Já existe um teste de rede em andamento.".into());
        }
        let aviso = Arc::new(Notify::new());
        *atual = Some(aviso.clone());
        Ok(Self { estado, aviso })
    }
}

impl Drop for Vaga<'_> {
    fn drop(&mut self) {
        *self.estado.em_andamento.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub async fn executar(estado: &EstadoRedeAtiva, consentimento: bool, destino: &str, amostras: usize, prazo: Duration) -> Result<ResultadoPing, String> {
    if !consentimento {
        return Err("O teste de ping só roda com o seu consentimento.".into());
    }
    let vaga = Vaga::pegar(estado)?;
    Ok(match medir(destino, amostras, prazo, &vaga.aviso).await {
        Medicao::Concluida(resumo) => ResultadoPing::Concluido { resumo },
        Medicao::SemResposta(resumo) => ResultadoPing::SemResposta { resumo },
        Medicao::Cancelada => ResultadoPing::Cancelado,
    })
}

/// `consentimento` precisa ser `true`: a tela só o envia depois do Continuar do diálogo
#[tauri::command]
pub async fn testar_ping(consentimento: bool, estado: State<'_, EstadoRedeAtiva>) -> Result<ResultadoPing, String> {
    executar(&estado, consentimento, DESTINO, AMOSTRAS, PRAZO_AMOSTRA).await
}

/// Sem teste em andamento não faz nada
#[tauri::command]
pub fn cancelar_ping(estado: State<'_, EstadoRedeAtiva>) {
    if let Some(aviso) = estado.em_andamento.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        aviso.notify_one();
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use tokio::net::TcpListener;

    const PRAZO: Duration = Duration::from_secs(2);

    async fn servidor() -> String {
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let _ = ouvinte.accept().await;
            }
        });
        format!("127.0.0.1:{porta}")
    }

    #[tokio::test]
    async fn sem_aval_recusa_e_nao_toca_a_rede() {
        let estado = EstadoRedeAtiva::default();
        // Destino que daria resposta: se tocasse a rede, o teste acusaria pelo estado
        let r = executar(&estado, false, &servidor().await, 3, PRAZO).await;
        assert!(r.is_err());
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn com_aval_mede_e_libera_a_vaga() {
        let estado = EstadoRedeAtiva::default();
        let r = executar(&estado, true, &servidor().await, 3, PRAZO).await.unwrap();
        assert!(matches!(r, ResultadoPing::Concluido { .. }));
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[test]
    fn um_teste_por_vez() {
        let estado = EstadoRedeAtiva::default();
        let primeira = Vaga::pegar(&estado).unwrap();
        assert!(Vaga::pegar(&estado).is_err());
        drop(primeira);
        assert!(Vaga::pegar(&estado).is_ok());
    }

    #[tokio::test]
    async fn aviso_de_cancelamento_encerra_o_teste_em_andamento() {
        let estado = EstadoRedeAtiva::default();
        let destino = servidor().await;
        let (resultado, _) = tokio::join!(executar(&estado, true, &destino, 1_000_000, PRAZO), async {
            // Espera o teste marcar "em andamento" e então cancela, como o command faz
            loop {
                if let Some(a) = estado.em_andamento.lock().unwrap().as_ref() {
                    a.notify_one();
                    break;
                }
                tokio::task::yield_now().await;
            }
        });
        assert_eq!(resultado.unwrap(), ResultadoPing::Cancelado);
    }
}
