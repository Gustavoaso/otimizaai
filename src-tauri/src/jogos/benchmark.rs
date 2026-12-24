//! Benchmark de FPS (RN25): detectar o jogo, medir com o PresentMon e guardar antes × depois.
//! Só no Windows; nos outros sistemas todo command devolve "indisponível". A tela nunca manda
//! caminho, argumento ou nome de processo: só o id de um jogo do catálogo, "antes"/"depois" e o
//! consentimento (D-035). Uma medição por vez; o resultado só é gravado se ela chegar ao fim.

use super::armazenamento::{self, AntesDepois, Medicao, Momento, Precisao};
use super::tipos::Jogo;
use super::{catalogo, instalados, medicao, presentmon};
use crate::EstadoColeta;
use rusqlite::Connection;
use serde::Serialize;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

pub const INDISPONIVEL: &str = "Indisponível: o Benchmark de FPS só existe no Windows.";

/// PREMISSA: o PresentMon encerra sozinho no tempo pedido; passados 10 s além disso o app o
/// encerra e usa o que foi gravado
const MARGEM_S: f64 = 10.0;
/// Tolerância ao medir o tempo de uma medição que acabou "no prazo"
const TOLERANCIA_S: f64 = 2.0;
/// Se o PresentMon sai antes disto, ele nem chegou a medir (ex.: sem permissão)
const FALHA_NA_PARTIDA_S: f64 = 5.0;

const JA_EM_ANDAMENTO: &str = "Já há uma medição em andamento.";

fn exigir_windows() -> Result<(), String> {
    if cfg!(windows) { Ok(()) } else { Err(INDISPONIVEL.into()) }
}

fn travar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- Regras puras ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fim {
    Medindo,
    Concluida,
    Interrompida,
}

/// Em que pé está a medição, sabendo se o PresentMon já saiu e há quantos segundos começou
pub fn classificar(saiu: bool, decorrido_s: f64, duracao_s: u32) -> Fim {
    let duracao = f64::from(duracao_s);
    if saiu {
        if decorrido_s + TOLERANCIA_S >= duracao { Fim::Concluida } else { Fim::Interrompida }
    } else if decorrido_s >= duracao + MARGEM_S {
        Fim::Concluida
    } else {
        Fim::Medindo
    }
}

pub fn motivo_anticheat(jogo: &Jogo) -> Option<String> {
    jogo.anticheat.map(|a| {
        format!("Usa o anticheat {a}, que pode tratar a captura de quadros como violação. O teste fica desligado até o jogo ser testado e liberado.")
    })
}

/// Valida o pedido de início. Ordem: consentimento, jogo, anticheat, momento
pub fn validar_inicio(jogo_id: &str, momento: &str, consentimento: bool) -> Result<(&'static Jogo, Momento), String> {
    if !consentimento {
        return Err("A medição só começa depois da sua confirmação.".into());
    }
    let jogo = catalogo::jogo_por_id(jogo_id).ok_or("Jogo não encontrado no catálogo do app.")?;
    if let Some(motivo) = motivo_anticheat(jogo) {
        return Err(motivo);
    }
    let momento = Momento::de_texto(momento).ok_or("Momento da medição inválido.")?;
    Ok((jogo, momento))
}

pub fn motivo_interrupcao(codigo: Option<i32>, decorrido_s: f64) -> String {
    if decorrido_s < FALHA_NA_PARTIDA_S && codigo != Some(0) {
        let c = codigo.map_or("sem código".to_string(), |c| c.to_string());
        format!("O PresentMon não conseguiu começar a medir ({c}). Ele pode precisar de permissão de administrador. Nada foi salvo e nada foi alterado no seu PC.")
    } else {
        "O jogo foi fechado durante a medição. Nada foi salvo e nada foi alterado no seu PC.".into()
    }
}

/// Calcula e grava a medição. Erro de CSV ou de banco vira texto para a tela
pub fn concluir(conn: &Connection, jogo: &Jogo, momento: Momento, csv: &str, agora: i64) -> Result<Medicao, String> {
    let e = medicao::estatisticas(csv).map_err(|e| e.texto().to_string())?;
    let faixa = jogo.faixa_fps.map(|f| (f.min, f.max));
    let m = Medicao::nova(jogo.id, momento, agora, presentmon::DURACAO_S, &e, faixa);
    armazenamento::gravar(conn, &m).map_err(|e| format!("Não foi possível salvar a medição: {e}"))?;
    Ok(m)
}

// ---------- Lista de jogos ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct UltimaMedicao {
    pub criado_em: i64,
    pub media_fps: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct JogoBenchmark {
    pub id: String,
    pub nome: String,
    pub steam_app_id: Option<u32>,
    pub genero: String,
    pub ano: u16,
    pub loja: &'static str,
    pub em_execucao: bool,
    /// Texto do bloqueio quando o jogo tem anticheat; `None` = pode medir
    pub bloqueio_anticheat: Option<String>,
    pub ultima: Option<UltimaMedicao>,
}

/// Jogos do catálogo instalados (só eles entram na lista), com o que a tela precisa de cada um
pub fn montar_lista(instalados: &[instalados::Instalado], processos: &[String], ultima: impl Fn(&str) -> Option<Medicao>) -> Vec<JogoBenchmark> {
    catalogo::JOGOS
        .iter()
        .filter_map(|j| {
            let inst = instalados.iter().find(|i| Some(i.steam_app_id) == j.steam_app_id)?;
            let pasta = inst.pasta.to_string_lossy();
            Some(JogoBenchmark {
                id: j.id.into(),
                nome: j.nome.into(),
                steam_app_id: j.steam_app_id,
                genero: j.genero.into(),
                ano: j.ano,
                loja: "Steam",
                em_execucao: !instalados::executaveis_do_jogo(processos, &pasta).is_empty(),
                bloqueio_anticheat: motivo_anticheat(j),
                ultima: ultima(j.id).map(|m| UltimaMedicao { criado_em: m.criado_em, media_fps: m.media_fps }),
            })
        })
        .collect()
}

// ---------- Leitura do sistema ----------

fn detectar_instalados() -> Vec<instalados::Instalado> {
    let ids: Vec<u32> = catalogo::JOGOS.iter().filter_map(|j| j.steam_app_id).collect();
    instalados::raiz_da_steam().map(|r| instalados::descobrir_steam(&r, &ids)).unwrap_or_default()
}

fn caminhos_dos_processos() -> Vec<String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes().values().filter_map(|p| p.exe().map(|e| e.to_string_lossy().into_owned())).collect()
}

// ---------- Estado e andamento ----------

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "fase", rename_all = "snake_case")]
pub enum Progresso {
    Ocioso,
    Medindo { jogo_id: String, momento: Momento, decorrido_s: u32, duracao_s: u32, quadros: u32, fps_agora: Option<f64> },
    Concluida { medicao: Medicao },
    Interrompida { jogo_id: String, aos_s: u32, motivo: String },
}

struct Sessao {
    filho: Child,
    jogo: &'static Jogo,
    momento: Momento,
    inicio: Instant,
    csv: PathBuf,
}

#[derive(Default)]
struct Interno {
    sessao: Option<Sessao>,
    /// Como a última medição terminou: a tela pode perguntar mais de uma vez
    fim: Option<Progresso>,
}

#[derive(Default)]
pub struct EstadoBenchmark {
    interno: Mutex<Interno>,
}

impl EstadoBenchmark {
    /// Há medição em andamento (a atualização espera, RN29.6)
    pub fn medindo(&self) -> bool {
        travar(&self.interno).sessao.is_some()
    }
}

/// Guarda a sessão nova só se não houver outra. Se houver, devolve a nova para quem chamou encerrá-la:
/// um `Child` descartado sem `kill` deixaria um PresentMon órfão gravando no mesmo CSV
fn instalar_sessao(interno: &mut Interno, nova: Sessao) -> Result<(), Sessao> {
    if interno.sessao.is_some() {
        return Err(nova);
    }
    interno.fim = None;
    interno.sessao = Some(nova);
    Ok(())
}

fn agora() -> i64 {
    crate::limpeza::comandos::agora()
}

fn avancar(interno: &mut Interno, db: &Mutex<crate::historico::db::Db>) -> Progresso {
    let Some(s) = interno.sessao.as_mut() else {
        return interno.fim.clone().unwrap_or(Progresso::Ocioso);
    };
    let status = s.filho.try_wait().unwrap_or(None);
    let decorrido = s.inicio.elapsed().as_secs_f64();
    match classificar(status.is_some(), decorrido, presentmon::DURACAO_S) {
        Fim::Medindo => {
            let csv = std::fs::read_to_string(&s.csv).unwrap_or_default();
            Progresso::Medindo {
            jogo_id: s.jogo.id.into(),
            momento: s.momento,
            decorrido_s: decorrido as u32,
            duracao_s: presentmon::DURACAO_S,
            quadros: medicao::tempos_de_quadro(&csv).map_or(0, |t| t.len() as u32),
            fps_agora: medicao::fps_agora(&csv),
            }
        }
        fim => {
            let mut s = interno.sessao.take().expect("sessão presente");
            if status.is_none() {
                let _ = s.filho.kill();
                let _ = s.filho.wait();
            }
            // Lê o CSV só depois de o PresentMon parar de escrever
            let csv = std::fs::read_to_string(&s.csv).unwrap_or_default();
            let _ = std::fs::remove_file(&s.csv);
            let resultado = match fim {
                Fim::Concluida => concluir(travar(db).conexao(), s.jogo, s.momento, &csv, agora())
                    .map(|medicao| Progresso::Concluida { medicao })
                    .unwrap_or_else(|motivo| Progresso::Interrompida { jogo_id: s.jogo.id.into(), aos_s: decorrido as u32, motivo }),
                _ => Progresso::Interrompida {
                    jogo_id: s.jogo.id.into(),
                    aos_s: decorrido as u32,
                    motivo: motivo_interrupcao(status.and_then(|st| st.code()), decorrido),
                },
            };
            interno.fim = Some(resultado.clone());
            resultado
        }
    }
}

// ---------- Commands ----------

/// Ids dos jogos do catálogo instalados neste PC (chip "Detectado neste PC" do Vai rodar?).
/// Fora do Windows devolve lista vazia: o Vai rodar? funciona em todos os sistemas
#[tauri::command]
pub async fn get_jogos_detectados() -> Vec<String> {
    let achados = tauri::async_runtime::spawn_blocking(detectar_instalados).await.unwrap_or_default();
    catalogo::JOGOS.iter().filter(|j| achados.iter().any(|i| Some(i.steam_app_id) == j.steam_app_id)).map(|j| j.id.to_string()).collect()
}

#[tauri::command]
pub async fn get_jogos_benchmark(estado: State<'_, EstadoColeta>) -> Result<Vec<JogoBenchmark>, String> {
    exigir_windows()?;
    let (inst, procs) = tauri::async_runtime::spawn_blocking(|| (detectar_instalados(), caminhos_dos_processos()))
        .await
        .map_err(|_| "A leitura dos jogos parou de forma inesperada.".to_string())?;
    let db = travar(&estado.db);
    Ok(montar_lista(&inst, &procs, |id| armazenamento::ultima_do_jogo(db.conexao(), id).ok().flatten()))
}

#[tauri::command]
pub fn verificar_presentmon(app: AppHandle) -> Result<presentmon::StatusPresentMon, String> {
    exigir_windows()?;
    let pasta = app.path().resource_dir().map_err(|_| "Não foi possível achar a pasta do app.".to_string())?;
    Ok(presentmon::StatusPresentMon { situacao: presentmon::localizar(&pasta).0, versao: presentmon::VERSAO })
}

#[tauri::command]
pub async fn iniciar_medicao(
    app: AppHandle,
    estado: State<'_, EstadoBenchmark>,
    jogo_id: String,
    momento: String,
    consentimento: bool,
) -> Result<(), String> {
    exigir_windows()?;
    let (jogo, momento) = validar_inicio(&jogo_id, &momento, consentimento)?;
    // Falha rápida; a checagem que vale é a de baixo, feita sob o mesmo lock da gravação
    if travar(&estado.interno).sessao.is_some() {
        return Err(JA_EM_ANDAMENTO.into());
    }
    let pasta = app.path().resource_dir().map_err(|_| "Não foi possível achar a pasta do app.".to_string())?;
    let (inst, procs) = tauri::async_runtime::spawn_blocking(|| (detectar_instalados(), caminhos_dos_processos()))
        .await
        .map_err(|_| "A leitura dos processos parou de forma inesperada.".to_string())?;
    let pasta_jogo = inst.iter().find(|i| Some(i.steam_app_id) == jogo.steam_app_id).map(|i| i.pasta.to_string_lossy().into_owned());
    let executaveis = pasta_jogo.map(|p| instalados::executaveis_do_jogo(&procs, &p)).unwrap_or_default();
    if executaveis.is_empty() {
        return Err("Não achei o jogo aberto. Abra o jogo e volte para iniciar a medição.".into());
    }
    let csv = std::env::temp_dir().join(format!("otimizaai-presentmon-{}.csv", std::process::id()));
    // Daqui até gravar a sessão não há `await`: verificar, conferir o hash, iniciar e guardar sob o mesmo lock
    let mut interno = travar(&estado.interno);
    if interno.sessao.is_some() {
        return Err(JA_EM_ANDAMENTO.into());
    }
    // Hash conferido logo antes de executar, depois da varredura (que pode demorar)
    let exe = match presentmon::localizar(&pasta) {
        (presentmon::Situacao::Ok, Some(exe)) => exe,
        (presentmon::Situacao::Ausente, _) => return Err("PresentMon não encontrado na pasta do app.".into()),
        _ => return Err("O PresentMon da pasta do app não é o esperado (checksum diferente). Reinstale o app.".into()),
    };
    let _ = std::fs::remove_file(&csv);
    let mut cmd = Command::new(&exe);
    cmd.args(presentmon::argumentos(&executaveis, &csv, presentmon::DURACAO_S)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: sem janela de console piscando por cima do jogo
        cmd.creation_flags(0x0800_0000);
    }
    let filho = cmd.spawn().map_err(|e| format!("Não foi possível iniciar o PresentMon: {e}"))?;
    if let Err(mut sobra) = instalar_sessao(&mut interno, Sessao { filho, jogo, momento, inicio: Instant::now(), csv }) {
        let _ = sobra.filho.kill();
        let _ = sobra.filho.wait();
        return Err(JA_EM_ANDAMENTO.into());
    }
    Ok(())
}

#[tauri::command]
pub fn get_progresso_medicao(estado: State<EstadoBenchmark>, coleta: State<EstadoColeta>) -> Result<Progresso, String> {
    exigir_windows()?;
    Ok(avancar(&mut travar(&estado.interno), &coleta.db))
}

/// Para e descarta a medição em andamento: nada é salvo
#[tauri::command]
pub fn cancelar_medicao(estado: State<EstadoBenchmark>) -> Result<(), String> {
    exigir_windows()?;
    let mut interno = travar(&estado.interno);
    if let Some(mut s) = interno.sessao.take() {
        let _ = s.filho.kill();
        let _ = s.filho.wait();
        let _ = std::fs::remove_file(&s.csv);
    }
    interno.fim = None;
    Ok(())
}

#[tauri::command]
pub fn get_resultado_benchmark(estado: State<EstadoColeta>, jogo_id: String) -> Result<Option<AntesDepois>, String> {
    exigir_windows()?;
    catalogo::jogo_por_id(&jogo_id).ok_or("Jogo não encontrado no catálogo do app.")?;
    armazenamento::antes_depois(travar(&estado.db).conexao(), &jogo_id).map_err(|e| format!("Não foi possível ler as medições: {e}"))
}

#[tauri::command]
pub fn get_precisao_estimativa(estado: State<EstadoColeta>) -> Result<Precisao, String> {
    exigir_windows()?;
    armazenamento::precisao(travar(&estado.db).conexao()).map_err(|e| format!("Não foi possível ler as medições: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jogos::tipos::FaixaFps;
    use instalados::Instalado;

    const CSV_OK: &str = "Application,MsBetweenPresents\n";

    fn csv(n: usize, ms: f64) -> String {
        CSV_OK.to_string() + &format!("jogo.exe,{ms}\n").repeat(n)
    }

    fn conexao() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(armazenamento::TABELAS).unwrap();
        c
    }

    #[test]
    fn classificar_o_andamento() {
        assert_eq!(classificar(false, 10.0, 60), Fim::Medindo);
        assert_eq!(classificar(false, 60.0, 60), Fim::Medindo);
        assert_eq!(classificar(false, 70.0, 60), Fim::Concluida);
        assert_eq!(classificar(true, 60.5, 60), Fim::Concluida);
        assert_eq!(classificar(true, 58.0, 60), Fim::Concluida);
        assert_eq!(classificar(true, 24.0, 60), Fim::Interrompida);
        assert_eq!(classificar(true, 0.0, 60), Fim::Interrompida);
    }

    #[test]
    fn inicio_exige_consentimento_e_recusa_anticheat() {
        assert!(validar_inicio("cyberpunk-2077", "antes", false).unwrap_err().contains("confirmação"));
        let (j, m) = validar_inicio("cyberpunk-2077", "antes", true).unwrap();
        assert_eq!((j.id, m), ("cyberpunk-2077", Momento::Antes));
        assert_eq!(validar_inicio("cyberpunk-2077", "depois", true).unwrap().1, Momento::Depois);
        let erro = validar_inicio("elden-ring", "antes", true).unwrap_err();
        assert!(erro.contains("Easy Anti-Cheat") && erro.contains("desligado"), "{erro}");
    }

    #[test]
    fn inicio_recusa_jogo_e_momento_invalidos() {
        assert_eq!(validar_inicio("nao-existe", "antes", true).unwrap_err(), "Jogo não encontrado no catálogo do app.");
        assert!(validar_inicio("", "antes", true).is_err());
        assert_eq!(validar_inicio("cyberpunk-2077", "agora", true).unwrap_err(), "Momento da medição inválido.");
        assert!(validar_inicio("cyberpunk-2077", "", true).is_err());
        // Argumento de processo nunca vem da tela: um id estranho é só "jogo não encontrado"
        assert!(validar_inicio("--output_file C:\\x", "antes", true).is_err());
    }

    #[test]
    fn motivo_da_interrupcao_distingue_partida_ruim_de_jogo_fechado() {
        assert!(motivo_interrupcao(Some(1), 1.0).contains("administrador"));
        assert!(motivo_interrupcao(None, 0.5).contains("sem código"));
        assert!(motivo_interrupcao(Some(0), 24.0).contains("fechado"));
        assert!(motivo_interrupcao(Some(1), 24.0).contains("fechado"));
    }

    #[test]
    fn concluir_calcula_e_grava_com_a_faixa_do_jogo() {
        let c = conexao();
        let mut jogo = *catalogo::jogo_por_id("cyberpunk-2077").unwrap();
        jogo.faixa_fps = Some(FaixaFps { min: 40, max: 55, contexto: "teste", confianca: "média" });
        let m = concluir(&c, &jogo, Momento::Antes, &csv(600, 20.0), 1_000).unwrap();
        assert!((m.media_fps - 50.0).abs() < 1e-9);
        assert_eq!((m.faixa_min, m.faixa_max, m.duracao_s), (Some(40), Some(55), presentmon::DURACAO_S));
        assert_eq!(armazenamento::ultima_do_jogo(&c, "cyberpunk-2077").unwrap().unwrap(), m);
    }

    #[test]
    fn concluir_com_csv_ruim_nao_grava_nada() {
        let c = conexao();
        let jogo = catalogo::jogo_por_id("cyberpunk-2077").unwrap();
        assert!(concluir(&c, jogo, Momento::Antes, "", 1).is_err());
        assert!(concluir(&c, jogo, Momento::Antes, &csv(3, 16.0), 1).unwrap_err().contains("poucos quadros"));
        assert!(concluir(&c, jogo, Momento::Antes, "Application\njogo.exe\n", 1).unwrap_err().contains("MsBetweenPresents"));
        assert!(armazenamento::ultima_do_jogo(&c, "cyberpunk-2077").unwrap().is_none());
    }

    #[test]
    fn lista_so_tem_jogo_instalado_e_marca_execucao_anticheat_e_ultima() {
        let inst = [
            Instalado { steam_app_id: 1_091_500, pasta: PathBuf::from("C:\\Steam\\steamapps\\common\\Cyberpunk 2077") },
            Instalado { steam_app_id: 1_245_620, pasta: PathBuf::from("C:\\Steam\\steamapps\\common\\ELDEN RING") },
            Instalado { steam_app_id: 999_999, pasta: PathBuf::from("C:\\Steam\\steamapps\\common\\Outro") },
        ];
        let procs = vec!["C:\\Steam\\steamapps\\common\\Cyberpunk 2077\\bin\\x64\\Cyberpunk2077.exe".to_string(), "C:\\Windows\\explorer.exe".to_string()];
        let ultima = |id: &str| (id == "cyberpunk-2077").then(|| medicao_ficticia(52.0));
        let lista = montar_lista(&inst, &procs, ultima);
        assert_eq!(lista.iter().map(|j| j.id.as_str()).collect::<Vec<_>>(), ["cyberpunk-2077", "elden-ring"]);
        assert!(lista[0].em_execucao && lista[0].bloqueio_anticheat.is_none());
        assert_eq!(lista[0].ultima, Some(UltimaMedicao { criado_em: 5, media_fps: 52.0 }));
        assert!(!lista[1].em_execucao && lista[1].ultima.is_none());
        assert!(lista[1].bloqueio_anticheat.as_deref().unwrap().contains("Easy Anti-Cheat"));
        assert!(montar_lista(&[], &procs, |_| None).is_empty());
    }

    fn medicao_ficticia(media: f64) -> Medicao {
        let e = medicao::Estatisticas { quadros: 100, media_fps: media, low1_fps: 30.0, frame_time_ms: 20.0, p95_ms: 25.0, p99_ms: 30.0, serie_ms: vec![20.0] };
        Medicao::nova("cyberpunk-2077", Momento::Antes, 5, 60, &e, None)
    }

    #[cfg(unix)]
    #[test]
    fn segunda_sessao_nao_sobrescreve_a_primeira_e_e_devolvida_para_encerrar() {
        let sessao = |id: &str| Sessao {
            filho: Command::new("sleep").arg("30").spawn().unwrap(),
            jogo: catalogo::jogo_por_id(id).unwrap(),
            momento: Momento::Antes,
            inicio: Instant::now(),
            csv: PathBuf::from("/tmp/nao-usado.csv"),
        };
        let mut interno = Interno::default();
        assert!(instalar_sessao(&mut interno, sessao("cyberpunk-2077")).is_ok());
        let mut sobra = instalar_sessao(&mut interno, sessao("baldurs-gate-3")).err().expect("recusada");
        // A primeira segue guardada; a segunda volta inteira, para o chamador matar o processo
        assert_eq!(interno.sessao.as_ref().unwrap().jogo.id, "cyberpunk-2077");
        assert_eq!(sobra.jogo.id, "baldurs-gate-3");
        assert!(sobra.filho.kill().is_ok());
        let _ = sobra.filho.wait();
        let mut primeira = interno.sessao.take().unwrap();
        let _ = primeira.filho.kill();
        let _ = primeira.filho.wait();
    }

    #[test]
    fn fora_do_windows_diz_indisponivel() {
        assert_eq!(exigir_windows().is_err(), !cfg!(windows));
        if !cfg!(windows) {
            assert!(exigir_windows().unwrap_err().starts_with("Indisponível"));
        }
    }
}
