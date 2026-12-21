//! Speed test de download (RN08a, D-061, D-077). A URL chega pronta: quem decide o destino é
//! `comandos.rs`, nunca a tela. Várias tarefas baixam blocos fixos em sequência com o mesmo
//! `Client`; só se lê o corpo e se contam os bytes, nada é gravado. A conta (aquecimento,
//! mediana, pico) mora em `janelas.rs`.

use super::janelas::{calcular_mbps, passou_do_teto, resumir, Janela, ResumoVelocidade};
use reqwest::{redirect::Policy, Client};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio::time::{interval, timeout, Instant, MissedTickBehavior};

#[derive(Debug, Clone, PartialEq)]
pub enum Medicao {
    Concluida {
        /// Tudo o que chegou, aquecimento incluído: é o que o teste gastou da franquia
        bytes: u64,
        resumo: ResumoVelocidade,
        /// Parou porque o total baixado bateu no teto de proteção, não pelo tempo
        limitado_pelo_teto: bool,
    },
    /// Sem rede, tempo esgotado na conexão, resposta HTTP de erro, corpo vazio ou nada medido
    Indisponivel,
    Cancelada,
}

#[derive(Debug, Clone, Copy)]
pub struct Parametros {
    pub conexoes: usize,
    /// Duração de cada janela de medição (1 s no app)
    pub janela: Duration,
    /// Quantas janelas até o fim do teste, aquecimento incluído
    pub janelas_total: usize,
    /// Quantas janelas do começo ficam fora da conta (slow start)
    pub aquecimento: usize,
    pub teto_bytes: u64,
    pub prazo_conexao: Duration,
}

/// O que a tela mostra ao vivo: uma emissão por janela
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Progresso {
    /// Janela concluída (1 = primeira)
    pub segundo: usize,
    /// Velocidade só desta janela
    pub mbps: f64,
    /// Total baixado até aqui
    pub bytes: u64,
    /// Ainda no aquecimento: este valor não entra no resultado
    pub aquecendo: bool,
}

/// Baixa o bloco de `url` de novo e de novo até ser abortada. Termina sozinha só em erro:
/// falha de conexão, resposta HTTP de erro, corte no meio ou corpo vazio.
async fn trabalhador(cliente: Client, url: String, total: Arc<AtomicU64>, teto_bytes: u64, aviso_teto: Arc<Notify>, prazo_conexao: Duration) {
    loop {
        let Ok(Ok(mut resposta)) = timeout(prazo_conexao, cliente.get(&url).send()).await else { return };
        if !resposta.status().is_success() {
            return;
        }
        let mut lidos: u64 = 0;
        loop {
            match resposta.chunk().await {
                Ok(Some(bloco)) => {
                    let n = bloco.len() as u64;
                    lidos += n;
                    if passou_do_teto(total.fetch_add(n, Ordering::Relaxed) + n, teto_bytes) {
                        aviso_teto.notify_one();
                    }
                }
                Ok(None) => break,
                Err(_) => return,
            }
        }
        if lidos == 0 {
            return; // corpo vazio: repetir seria um laço de requisições sem dados
        }
    }
}

/// `cancelar` interrompe a qualquer momento, inclusive esperando a conexão. `ao_progredir` roda uma
/// vez por janela.
pub async fn medir(url: &str, p: Parametros, cancelar: &Notify, ao_progredir: &(dyn Fn(Progresso) + Send + Sync)) -> Medicao {
    // Sem seguir redirecionamento: o destino fica sendo só o fixado no Rust. Sem a feature http2,
    // o reqwest fala HTTP/1.1: cada tarefa usa a sua própria conexão TCP.
    let Ok(cliente) = Client::builder().redirect(Policy::none()).build() else {
        return Medicao::Indisponivel;
    };
    let total = Arc::new(AtomicU64::new(0));
    let aviso_teto = Arc::new(Notify::new());
    let mut tarefas = JoinSet::new();
    for _ in 0..p.conexoes {
        tarefas.spawn(trabalhador(cliente.clone(), url.to_string(), total.clone(), p.teto_bytes, aviso_teto.clone(), p.prazo_conexao));
    }

    let mut relogio = interval(p.janela);
    relogio.set_missed_tick_behavior(MissedTickBehavior::Delay);
    relogio.tick().await; // o primeiro tick é imediato
    let mut ultimo_tick = Instant::now();
    let mut ate_o_tick_anterior: u64 = 0;
    let mut janelas: Vec<Janela> = Vec::new();
    let mut limitado_pelo_teto = false;
    let mut mortas = 0;

    loop {
        tokio::select! {
            biased;
            _ = cancelar.notified() => return Medicao::Cancelada,
            _ = aviso_teto.notified() => {
                limitado_pelo_teto = true;
                break;
            }
            _ = relogio.tick() => {
                let agora = total.load(Ordering::Relaxed);
                let segundos = ultimo_tick.elapsed().as_secs_f64();
                ultimo_tick = Instant::now();
                let janela = Janela { bytes: agora - ate_o_tick_anterior, segundos };
                ate_o_tick_anterior = agora;
                janelas.push(janela);
                ao_progredir(Progresso {
                    segundo: janelas.len(),
                    mbps: calcular_mbps(janela.bytes, janela.segundos).unwrap_or(0.0),
                    bytes: agora,
                    aquecendo: janelas.len() <= p.aquecimento,
                });
                if passou_do_teto(agora, p.teto_bytes) {
                    limitado_pelo_teto = true;
                    break;
                }
                if janelas.len() >= p.janelas_total {
                    break;
                }
            }
            Some(_) = tarefas.join_next(), if !tarefas.is_empty() => {
                mortas += 1;
                if mortas >= p.conexoes {
                    break;
                }
            }
        }
    }
    tarefas.abort_all();

    let bytes = total.load(Ordering::Relaxed);
    // PREMISSA: o pedaço final só conta se durou ao menos meia janela; senão a velocidade dele seria ruído
    let sobra = ultimo_tick.elapsed();
    if sobra >= p.janela / 2 {
        janelas.push(Janela { bytes: bytes - ate_o_tick_anterior, segundos: sobra.as_secs_f64() });
    }
    match resumir(&janelas, p.aquecimento) {
        Some(resumo) if bytes > 0 => Medicao::Concluida { bytes, resumo, limitado_pelo_teto },
        _ => Medicao::Indisponivel,
    }
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;
    use std::sync::Mutex;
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

    /// Como a Cloudflare: atende GET após GET na mesma conexão, cada um com `tamanho` bytes mandados
    /// em pedaços de 10 KB com `pausa` entre eles (limita a velocidade a ~10 KB por `pausa`)
    async fn servidor_continuo(tamanho: usize, pausa: Duration) -> String {
        let ouvinte = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = ouvinte.accept().await else { return };
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    while matches!(s.read(&mut buf).await, Ok(n) if n > 0) {
                        if s.write_all(ok(tamanho).as_bytes()).await.is_err() {
                            return;
                        }
                        let mut falta = tamanho;
                        while falta > 0 {
                            let n = falta.min(10_000);
                            if s.write_all(&vec![7u8; n]).await.is_err() {
                                return;
                            }
                            falta -= n;
                            if !pausa.is_zero() {
                                tokio::time::sleep(pausa).await;
                            }
                        }
                    }
                });
            }
        });
        format!("http://127.0.0.1:{porta}/")
    }

    const DOIS_S: Duration = Duration::from_secs(2);
    const SEM_PAUSA: Duration = Duration::ZERO;

    fn parametros(janela_ms: u64, janelas_total: usize, teto_bytes: u64) -> Parametros {
        Parametros { conexoes: 4, janela: Duration::from_millis(janela_ms), janelas_total, aquecimento: 1, teto_bytes, prazo_conexao: DOIS_S }
    }

    async fn rodar(url: &str, p: Parametros) -> Medicao {
        medir(url, p, &Notify::new(), &|_| {}).await
    }

    #[tokio::test]
    async fn mede_pelo_tempo_das_janelas_descartando_o_aquecimento() {
        let url = servidor_continuo(100_000, Duration::from_millis(5)).await;
        match rodar(&url, parametros(100, 5, u64::MAX)).await {
            Medicao::Concluida { bytes, resumo, limitado_pelo_teto } => {
                assert!(!limitado_pelo_teto);
                assert!(bytes > 0);
                // 5 janelas, a 1ª é aquecimento
                assert_eq!(resumo.janelas, 4);
                assert!(resumo.sustentada_mbps > 0.0);
                assert!(resumo.pico_mbps >= resumo.sustentada_mbps);
            }
            outro => panic!("esperava Concluida, veio {outro:?}"),
        }
    }

    #[tokio::test]
    async fn usa_as_quatro_conexoes_ao_mesmo_tempo() {
        // Cada conexão é limitada pelo servidor (10 KB por pausa): com 4 a velocidade soma
        let url = servidor_continuo(1_000_000, Duration::from_millis(5)).await;
        let url = url.as_str();
        let sustentada = |p: Parametros| async move {
            let Medicao::Concluida { resumo, .. } = rodar(url, p).await else { panic!("esperava Concluida") };
            resumo.sustentada_mbps
        };
        let uma = sustentada(Parametros { conexoes: 1, ..parametros(200, 4, u64::MAX) }).await;
        let quatro = sustentada(parametros(200, 4, u64::MAX)).await;
        assert!(quatro > uma * 2.0, "uma={uma} quatro={quatro}");
    }

    #[tokio::test]
    async fn avisa_o_progresso_a_cada_janela_e_marca_o_aquecimento() {
        let url = servidor_continuo(100_000, Duration::from_millis(5)).await;
        let eventos: Mutex<Vec<Progresso>> = Mutex::new(Vec::new());
        let r = medir(&url, parametros(100, 4, u64::MAX), &Notify::new(), &|p| eventos.lock().unwrap().push(p)).await;
        assert!(matches!(r, Medicao::Concluida { .. }));
        let eventos = eventos.into_inner().unwrap();
        assert_eq!(eventos.iter().map(|e| e.segundo).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        assert_eq!(eventos.iter().map(|e| e.aquecendo).collect::<Vec<_>>(), vec![true, false, false, false]);
        assert!(eventos.windows(2).all(|par| par[1].bytes >= par[0].bytes));
        assert!(eventos.iter().skip(1).all(|e| e.mbps > 0.0));
    }

    #[tokio::test]
    async fn teto_de_bytes_para_o_teste_e_marca_limitado() {
        // ~4 MB/s no total; o teto de 2,8 MB chega perto de 0,7 s, bem antes das 50 janelas de 200 ms
        let url = servidor_continuo(250_000, Duration::from_millis(10)).await;
        let antes = Instant::now();
        match rodar(&url, parametros(200, 50, 2_800_000)).await {
            Medicao::Concluida { bytes, limitado_pelo_teto, .. } => {
                assert!(limitado_pelo_teto);
                assert!(bytes >= 2_800_000);
            }
            outro => panic!("esperava Concluida, veio {outro:?}"),
        }
        assert!(antes.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn cancelar_no_meio_da_medicao_responde_logo() {
        let url = servidor_continuo(1_000_000, Duration::from_millis(10)).await;
        let cancelar = Notify::new();
        let antes = Instant::now();
        let (r, _) = tokio::join!(medir(&url, parametros(200, 50, u64::MAX), &cancelar, &|_| {}), async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            cancelar.notify_one();
        });
        assert_eq!(r, Medicao::Cancelada);
        assert!(antes.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn cancelar_ja_pedido_responde_na_hora_mesmo_esperando_o_servidor() {
        let mudo = servidor(String::new(), vec![], false).await;
        let cancelar = Notify::new();
        cancelar.notify_one();
        let antes = Instant::now();
        let r = medir(&mudo, parametros(200, 50, u64::MAX), &cancelar, &|_| {}).await;
        assert_eq!(r, Medicao::Cancelada);
        assert!(antes.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn erros_http_e_redirecionamento_sao_indisponivel() {
        for linha in ["403 Forbidden", "429 Too Many Requests", "500 Internal Server Error", "503 Service Unavailable"] {
            let url = servidor(format!("HTTP/1.1 {linha}\r\nContent-Length: 0\r\n\r\n"), vec![], false).await;
            assert_eq!(rodar(&url, parametros(200, 10, u64::MAX)).await, Medicao::Indisponivel, "{linha}");
        }
        // O destino do 302 é um servidor vivo que daria 200 com corpo: seguindo o redirecionamento
        // o resultado seria Concluida, então só `Policy::none()` faz esta asserção passar.
        let destino = servidor_continuo(50_000, Duration::from_millis(5)).await;
        let url = servidor(format!("HTTP/1.1 302 Found\r\nLocation: {destino}\r\nContent-Length: 0\r\n\r\n"), vec![], false).await;
        assert_eq!(rodar(&url, parametros(200, 10, u64::MAX)).await, Medicao::Indisponivel);
    }

    #[tokio::test]
    async fn corpo_vazio_e_conexao_cortada_no_meio_sao_indisponivel() {
        let vazio = servidor(ok(0), vec![], false).await;
        assert_eq!(rodar(&vazio, parametros(200, 10, u64::MAX)).await, Medicao::Indisponivel);
        // Declara 10000 e fecha com 100: o reqwest acusa erro no corpo
        let cortado = servidor(ok(10_000), vec![1; 100], false).await;
        assert_eq!(rodar(&cortado, parametros(200, 10, u64::MAX)).await, Medicao::Indisponivel);
    }

    #[tokio::test]
    async fn sem_servidor_e_sem_resposta_na_conexao_sao_indisponivel() {
        // Porta que ninguém escuta
        assert_eq!(rodar("http://127.0.0.1:1/", parametros(200, 10, u64::MAX)).await, Medicao::Indisponivel);
        let mudo = servidor(String::new(), vec![], false).await;
        let p = Parametros { prazo_conexao: Duration::from_millis(200), ..parametros(100, 6, u64::MAX) };
        assert_eq!(rodar(&mudo, p).await, Medicao::Indisponivel);
    }

    #[tokio::test]
    async fn servidor_sem_pausa_nao_trava_e_mede() {
        let url = servidor_continuo(1_000_000, SEM_PAUSA).await;
        assert!(matches!(rodar(&url, parametros(100, 3, u64::MAX)).await, Medicao::Concluida { .. }));
    }
}
