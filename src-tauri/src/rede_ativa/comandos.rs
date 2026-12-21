//! Commands do ping e do speed test de download (RN08, RN08a). A tela só passa o aval de
//! consentimento: destino, número de amostras, teto e prazos são fixos aqui. Um teste por vez; o resultado não é guardado em lugar nenhum.

use super::download::{self, Parametros, Progresso};
use super::ping::{medir, Medicao};
use super::regras::Resumo;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Notify;

/// Fixo no código (RN08a): nunca vem da tela
const DESTINO: &str = "speed.cloudflare.com:443";
const AMOSTRAS: usize = 10;
/// PREMISSA: 3 s por amostra; passado isso a amostra conta como perdida (30 s no pior caso)
const PRAZO_AMOSTRA: Duration = Duration::from_secs(3);

/// Fixo no código (RN08a, D-061, D-077): nunca vem da tela. Cada GET baixa um bloco de tamanho
/// constante; as tarefas repetem o GET até o fim da janela de medição.
/// PREMISSA: `bytes=25000000` é aceito pela Cloudflare (os 100 MB do teste anterior davam 403 e
/// 99.999.999 davam 200, conferido em 2026-12-16); 25 MB não foi conferido com rede real. Se
/// for recusado, o app mostra "indisponível".
const URL_DOWNLOAD: &str = "https://speed.cloudflare.com/__down?bytes=25000000";
/// Teto total de dados (proteção da franquia): o aviso da RN08a diz "até 2 GB"
const TETO_BYTES: u64 = 2_000_000_000;
const CONEXOES: usize = 4;
/// 10 janelas de 1 s; a 1ª é aquecimento e não entra na conta (RN08a)
const JANELA: Duration = Duration::from_secs(1);
const JANELAS_TOTAL: usize = 10;
const AQUECIMENTO: usize = 1;
/// PREMISSA: 10 s para a Cloudflare começar a responder cada GET
const PRAZO_CONEXAO: Duration = Duration::from_secs(10);
/// Evento que a tela escuta para mostrar a velocidade de cada segundo
const EVENTO_PROGRESSO: &str = "download-progresso";

const PARAMETROS: Parametros = Parametros {
    conexoes: CONEXOES,
    janela: JANELA,
    janelas_total: JANELAS_TOTAL,
    aquecimento: AQUECIMENTO,
    teto_bytes: TETO_BYTES,
    prazo_conexao: PRAZO_CONEXAO,
};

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
    /// `limitado_pelo_teto`: parou pelo teto de dados e não pelo tempo; a conexão pode ser mais rápida
    Concluido { sustentada_mbps: f64, pico_mbps: f64, bytes: u64, segundos: f64, conexoes: usize, limitado_pelo_teto: bool },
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
    parametros: Parametros,
    ao_progredir: &(dyn Fn(Progresso) + Send + Sync),
) -> Result<ResultadoDownload, String> {
    if !consentimento {
        return Err("O teste de velocidade só roda com o seu consentimento.".into());
    }
    let vaga = Vaga::pegar(estado)?;
    Ok(match download::medir(url, parametros, &vaga.aviso, ao_progredir).await {
        download::Medicao::Concluida { bytes, resumo, limitado_pelo_teto } => ResultadoDownload::Concluido {
            sustentada_mbps: resumo.sustentada_mbps,
            pico_mbps: resumo.pico_mbps,
            bytes,
            segundos: resumo.segundos,
            conexoes: parametros.conexoes,
            limitado_pelo_teto,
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
pub async fn testar_download(consentimento: bool, app: AppHandle, estado: State<'_, EstadoRedeAtiva>) -> Result<ResultadoDownload, String> {
    // Se o evento não chegar à tela, o teste segue: o resultado final vem na resposta do command
    let avisar = |p: Progresso| {
        let _ = app.emit(EVENTO_PROGRESSO, p);
    };
    executar_download(&estado, consentimento, URL_DOWNLOAD, PARAMETROS, &avisar).await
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

    fn parametros(janelas_total: usize, teto_bytes: u64) -> Parametros {
        Parametros { conexoes: 2, janela: Duration::from_millis(100), janelas_total, aquecimento: 1, teto_bytes, prazo_conexao: PRAZO }
    }

    /// Atende GET após GET (como a Cloudflare), com corpo pequeno
    async fn servidor_de_blocos() -> String {
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", ouvinte.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = ouvinte.accept().await {
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut buf = [0u8; 1024];
                    while matches!(s.read(&mut buf).await, Ok(n) if n > 0) {
                        let resposta = [ok(20_000).into_bytes(), vec![1; 20_000]].concat();
                        if s.write_all(&resposta).await.is_err() {
                            return;
                        }
                        tokio::time::sleep(Duration::from_millis(2)).await;
                    }
                });
            }
        });
        url
    }

    #[test]
    fn constantes_do_teste_batem_com_a_regra_rn08a() {
        // RN08a: 4 conexões, ~10 s com o 1º segundo de aquecimento, teto de 2 GB, bloco fixo de 25 MB
        assert_eq!(PARAMETROS.conexoes, 4);
        assert_eq!(PARAMETROS.janela * PARAMETROS.janelas_total as u32, Duration::from_secs(10));
        assert_eq!(PARAMETROS.aquecimento, 1);
        assert_eq!(PARAMETROS.teto_bytes, 2_000_000_000);
        assert_eq!(URL_DOWNLOAD, "https://speed.cloudflare.com/__down?bytes=25000000");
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
        let r = executar_download(&estado, false, &url, parametros(3, 1000), &|_| {}).await;
        assert!(r.is_err());
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(conexoes.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn download_com_aval_mede_em_mbps_e_libera_a_vaga() {
        let estado = EstadoRedeAtiva::default();
        let url = servidor_de_blocos().await;
        match executar_download(&estado, true, &url, parametros(4, u64::MAX), &|_| {}).await.unwrap() {
            ResultadoDownload::Concluido { sustentada_mbps, pico_mbps, bytes, conexoes, limitado_pelo_teto, .. } => {
                assert!(sustentada_mbps > 0.0);
                assert!(pico_mbps >= sustentada_mbps);
                assert!(bytes > 0);
                assert_eq!(conexoes, 2);
                assert!(!limitado_pelo_teto);
            }
            outro => panic!("esperava Concluido, veio {outro:?}"),
        }
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn teto_de_bytes_vira_limitado_pelo_teto() {
        let estado = EstadoRedeAtiva::default();
        let url = servidor_de_blocos().await;
        // Janelas longas (100 ms x 100) e teto baixo: só o teto pode encerrar o teste
        match executar_download(&estado, true, &url, parametros(100, 3_000_000), &|_| {}).await.unwrap() {
            ResultadoDownload::Concluido { limitado_pelo_teto, bytes, .. } => {
                assert!(limitado_pelo_teto);
                assert!(bytes >= 3_000_000);
            }
            outro => panic!("esperava Concluido, veio {outro:?}"),
        }
    }

    #[tokio::test]
    async fn download_com_erro_http_vira_indisponivel_e_libera_a_vaga() {
        let estado = EstadoRedeAtiva::default();
        let url = servidor_http("HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n".into(), vec![], false).await;
        let r = executar_download(&estado, true, &url, parametros(3, 1000), &|_| {}).await.unwrap();
        assert_eq!(r, ResultadoDownload::Indisponivel);
        assert!(estado.em_andamento.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn download_nao_roda_junto_com_outro_teste() {
        let estado = EstadoRedeAtiva::default();
        let _vaga = Vaga::pegar(&estado).unwrap();
        let url = servidor_http(ok(100), vec![0; 100], false).await;
        assert!(executar_download(&estado, true, &url, parametros(3, 1000), &|_| {}).await.is_err());
    }

    #[tokio::test]
    async fn aviso_de_cancelamento_encerra_o_download_em_andamento() {
        let estado = EstadoRedeAtiva::default();
        let url = servidor_de_blocos().await;
        let (resultado, _) = tokio::join!(executar_download(&estado, true, &url, parametros(1000, u64::MAX), &|_| {}), async {
            loop {
                let ativo = estado.em_andamento.lock().unwrap().is_some();
                if ativo {
                    tokio::time::sleep(Duration::from_millis(250)).await;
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
