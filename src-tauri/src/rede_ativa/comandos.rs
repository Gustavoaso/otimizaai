//! Commands do ping e do speed test de download (RN08, RN08a). A tela só passa o aval de
//! consentimento: destino, número de amostras, teto e prazos são fixos aqui. Um teste por vez; o resultado não é guardado em lugar nenhum.

use super::download::{self, calcular_mbps};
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

/// Fixo no código (RN08a, D-061): nunca vem da tela. O teto de bytes vai junto na URL.
/// PREMISSA: conferido com curl em 2026-12-16: `bytes=100000000` dá HTTP 403 e `bytes=99999999`
/// dá 200 com o corpo inteiro; por isso o teto é 1 byte abaixo dos 100 MB. Se a Cloudflare mudar o
/// limite, o app mostra "indisponível".
const URL_DOWNLOAD: &str = "https://speed.cloudflare.com/__down?bytes=99999999";
const TETO_BYTES: u64 = 99_999_999;
/// PREMISSA: 10 s para a Cloudflare começar a responder (o tempo de leitura não conta isso)
const PRAZO_CONEXAO: Duration = Duration::from_secs(10);
/// D-061: 15 s de leitura, a contar do início da resposta
const PRAZO_LEITURA: Duration = Duration::from_secs(15);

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

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum ResultadoDownload {
    /// `acima_de`: bateu no teto de bytes antes do prazo; `mbps` é o mínimo, não a medida exata
    Concluido { mbps: f64, bytes: u64, segundos: f64, acima_de: bool },
    Indisponivel,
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

pub async fn executar_download(
    estado: &EstadoRedeAtiva,
    consentimento: bool,
    url: &str,
    teto_bytes: u64,
    prazo_conexao: Duration,
    prazo_leitura: Duration,
) -> Result<ResultadoDownload, String> {
    if !consentimento {
        return Err("O teste de velocidade só roda com o seu consentimento.".into());
    }
    let vaga = Vaga::pegar(estado)?;
    Ok(match download::medir(url, teto_bytes, prazo_conexao, prazo_leitura, &vaga.aviso).await {
        download::Medicao::Concluida { bytes, segundos, acima_de } => match calcular_mbps(bytes, segundos) {
            Some(mbps) => ResultadoDownload::Concluido { mbps, bytes, segundos, acima_de },
            None => ResultadoDownload::Indisponivel,
        },
        download::Medicao::Indisponivel => ResultadoDownload::Indisponivel,
        download::Medicao::Cancelada => ResultadoDownload::Cancelado,
    })
}

fn avisar_cancelamento(estado: &EstadoRedeAtiva) {
    if let Some(aviso) = estado.em_andamento.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        aviso.notify_one();
    }
}

/// `consentimento` precisa ser `true`: a tela só o envia depois do Continuar do diálogo
#[tauri::command]
pub async fn testar_download(consentimento: bool, estado: State<'_, EstadoRedeAtiva>) -> Result<ResultadoDownload, String> {
    executar_download(&estado, consentimento, URL_DOWNLOAD, TETO_BYTES, PRAZO_CONEXAO, PRAZO_LEITURA).await
}

/// Sem teste em andamento não faz nada
#[tauri::command]
pub fn cancelar_download(estado: State<'_, EstadoRedeAtiva>) {
    avisar_cancelamento(&estado);
}

/// `consentimento` precisa ser `true`: a tela só o envia depois do Continuar do diálogo
#[tauri::command]
pub async fn testar_ping(consentimento: bool, estado: State<'_, EstadoRedeAtiva>) -> Result<ResultadoPing, String> {
    executar(&estado, consentimento, DESTINO, AMOSTRAS, PRAZO_AMOSTRA).await
}

/// Sem teste em andamento não faz nada
#[tauri::command]
pub fn cancelar_ping(estado: State<'_, EstadoRedeAtiva>) {
    avisar_cancelamento(&estado);
}

#[cfg(test)]
mod testes {
    use super::*;
    use super::super::download::testes::{ok, servidor as servidor_http};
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

    #[tokio::test]
    async fn download_sem_aval_recusa_e_nao_toca_a_rede() {
        let estado = EstadoRedeAtiva::default();
        // Servidor que conta conexões: sem aval, nenhuma pode chegar
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", ouvinte.local_addr().unwrap());
        let conexoes = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let contador = conexoes.clone();
        tokio::spawn(async move {
            while ouvinte.accept().await.is_ok() {
                contador.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        });
        let r = executar_download(&estado, false, &url, 1000, PRAZO, PRAZO).await;
        assert!(r.is_err());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(conexoes.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn download_com_aval_mede_em_mbps_e_libera_a_vaga() {
        let estado = EstadoRedeAtiva::default();
        let url = servidor_http(ok(4000), vec![0; 4000], false).await;
        match executar_download(&estado, true, &url, 1_000_000, PRAZO, PRAZO).await.unwrap() {
            ResultadoDownload::Concluido { mbps, bytes, acima_de, .. } => {
                assert!(mbps > 0.0);
                assert_eq!(bytes, 4000);
                assert!(!acima_de);
            }
            outro => panic!("esperava Concluido, veio {outro:?}"),
        }
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn download_com_erro_http_vira_indisponivel_e_libera_a_vaga() {
        let estado = EstadoRedeAtiva::default();
        let url = servidor_http("HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n".into(), vec![], false).await;
        let r = executar_download(&estado, true, &url, 1000, PRAZO, PRAZO).await.unwrap();
        assert_eq!(r, ResultadoDownload::Indisponivel);
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn download_nao_roda_junto_com_outro_teste() {
        let estado = EstadoRedeAtiva::default();
        let _vaga = Vaga::pegar(&estado).unwrap();
        let url = servidor_http(ok(100), vec![0; 100], false).await;
        assert!(executar_download(&estado, true, &url, 1000, PRAZO, PRAZO).await.is_err());
    }

    #[tokio::test]
    async fn aviso_de_cancelamento_encerra_o_download_em_andamento() {
        let estado = EstadoRedeAtiva::default();
        // Declara muito e segura a conexão: só acaba por cancelamento
        let url = servidor_http(ok(10_000_000), vec![1; 100], true).await;
        let longo = Duration::from_secs(20);
        let (resultado, _) = tokio::join!(executar_download(&estado, true, &url, 1_000_000_000, longo, longo), async {
            loop {
                let ativo = estado.em_andamento.lock().unwrap().is_some();
                if ativo {
                    avisar_cancelamento(&estado);
                    break;
                }
                tokio::task::yield_now().await;
            }
        });
        assert_eq!(resultado.unwrap(), ResultadoDownload::Cancelado);
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }
}
