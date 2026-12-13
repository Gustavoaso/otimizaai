//! Commands do Explorar disco. A varredura roda em segundo plano (thread própria, fora da coleta
//! de 1 s) e avisa a tela por eventos: `explorar-progresso` e `explorar-fim`.
//! A tela nunca manda caminho para ler nem comando para rodar além da pasta que o usuário
//! escolheu: o resto (navegar, abrir no gerenciador) usa o id de uma pasta já varrida (D-035).

use super::recentes::{self, Recente};
use super::varredura::{ErroVarredura, Fim, Nivel, Varredura};
use crate::EstadoColeta;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::Disks;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub struct EstadoExplorar {
    /// A varredura fica aqui parada; enquanto roda, a thread de varredura é a dona dela
    varredura: Mutex<Option<Varredura>>,
    rodando: Arc<AtomicBool>,
    cancelar: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FimVarredura {
    /// "concluida", "cancelada" ou "falhou"
    pub estado: String,
    pub segundos: f64,
    pub itens: u64,
    pub bytes: u64,
    pub pode_continuar: bool,
    pub mensagem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Atalho {
    pub nome: String,
    pub caminho: String,
}

/// Avisa a tela se a thread de varredura morrer sem terminar (pânico), para ela não ficar esperando
struct GuardaDaThread {
    app: AppHandle,
    rodando: Arc<AtomicBool>,
    terminou: bool,
}

impl Drop for GuardaDaThread {
    fn drop(&mut self) {
        self.rodando.store(false, Ordering::SeqCst);
        if !self.terminou {
            let fim = FimVarredura {
                estado: "falhou".into(),
                segundos: 0.0,
                itens: 0,
                bytes: 0,
                pode_continuar: false,
                mensagem: Some("A varredura parou de forma inesperada. Tente de novo.".into()),
            };
            let _ = self.app.emit("explorar-fim", fim);
        }
    }
}

fn travar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Espaço usado do disco que contém `pasta`: o ponto de montagem mais longo que é prefixo dela
fn usado_do_disco_da_pasta(pasta: &Path, discos: &[(PathBuf, u64)]) -> Option<u64> {
    discos
        .iter()
        .filter(|(montagem, _)| pasta.starts_with(montagem))
        .max_by_key(|(montagem, _)| montagem.as_os_str().len())
        .map(|(_, usado)| *usado)
}

fn usado_do_disco(pasta: &Path) -> Option<u64> {
    let discos: Vec<(PathBuf, u64)> = Disks::new_with_refreshed_list()
        .iter()
        .map(|d| (d.mount_point().to_path_buf(), d.total_space().saturating_sub(d.available_space())))
        .collect();
    usado_do_disco_da_pasta(pasta, &discos)
}

fn agora() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[tauri::command]
pub fn iniciar_varredura(
    app: AppHandle,
    estado: State<EstadoExplorar>,
    caminho: String,
) -> Result<(), ErroVarredura> {
    let pasta = PathBuf::from(&caminho);
    if estado.rodando.load(Ordering::SeqCst) {
        return Err(ErroVarredura::novo("ocupado", "Já existe uma varredura em andamento.", &pasta));
    }
    let varredura = Varredura::nova(&pasta, usado_do_disco(&pasta))?;
    *travar(&estado.varredura) = Some(varredura);
    correr_em_segundo_plano(app, &estado)
        .map_err(|m| ErroVarredura::novo("ocupado", m, &pasta))
}

/// Retoma uma varredura cancelada do ponto onde parou
#[tauri::command]
pub fn continuar_varredura(app: AppHandle, estado: State<EstadoExplorar>) -> Result<(), String> {
    if !travar(&estado.varredura).as_ref().is_some_and(|v| v.pode_continuar()) {
        return Err("Não há varredura para continuar.".into());
    }
    correr_em_segundo_plano(app, &estado)
}

#[tauri::command]
pub fn cancelar_varredura(estado: State<EstadoExplorar>) {
    estado.cancelar.store(true, Ordering::SeqCst);
}

fn correr_em_segundo_plano(app: AppHandle, estado: &EstadoExplorar) -> Result<(), String> {
    if estado.rodando.swap(true, Ordering::SeqCst) {
        return Err("Já existe uma varredura em andamento.".into());
    }
    let Some(mut varredura) = travar(&estado.varredura).take() else {
        estado.rodando.store(false, Ordering::SeqCst);
        return Err("Não há varredura para executar.".into());
    };
    estado.cancelar.store(false, Ordering::SeqCst);
    let rodando = estado.rodando.clone();
    let cancelar = estado.cancelar.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guarda = GuardaDaThread { app: app.clone(), rodando, terminou: false };
        let fim = varredura.executar(&cancelar, &mut |p| {
            let _ = app.emit("explorar-progresso", p);
        });
        let resumo = FimVarredura {
            estado: if fim == Fim::Concluida { "concluida" } else { "cancelada" }.into(),
            segundos: varredura.segundos(),
            itens: varredura.itens(),
            bytes: varredura.bytes(),
            pode_continuar: varredura.pode_continuar(),
            mensagem: None,
        };
        if fim == Fim::Concluida {
            let recente = Recente {
                caminho: varredura.raiz().to_string_lossy().into_owned(),
                quando: agora(),
                bytes: varredura.bytes(),
            };
            let coleta = app.state::<EstadoColeta>();
            // Falha ao guardar a lista de recentes não estraga a varredura
            let _ = recentes::registrar(&travar(&coleta.db), recente);
        }
        *travar(&app.state::<EstadoExplorar>().varredura) = Some(varredura);
        guarda.terminou = true;
        // Libera antes de avisar: a tela pode pedir o resultado assim que recebe o evento
        guarda.rodando.store(false, Ordering::SeqCst);
        let _ = app.emit("explorar-fim", resumo);
    });
    Ok(())
}

#[tauri::command]
pub fn explorar_nivel(estado: State<EstadoExplorar>, id: usize) -> Result<Nivel, String> {
    let mut varredura = travar(&estado.varredura);
    varredura
        .as_mut()
        .ok_or_else(|| "Não há resultado de varredura (ela ainda está em andamento ou não foi feita).".to_string())?
        .nivel(id)
        .ok_or_else(|| "Pasta não encontrada no resultado.".to_string())
}

#[tauri::command]
pub fn get_recentes_explorar(estado: State<EstadoColeta>) -> Vec<Recente> {
    recentes::carregar(&travar(&estado.db))
}

#[tauri::command]
pub fn get_atalhos_explorar(app: AppHandle) -> Vec<Atalho> {
    let pastas = app.path();
    [
        ("Início", pastas.home_dir()),
        ("Downloads", pastas.download_dir()),
        ("Área de Trabalho", pastas.desktop_dir()),
        ("Documentos", pastas.document_dir()),
    ]
    .into_iter()
    .filter_map(|(nome, caminho)| {
        let caminho = caminho.ok().filter(|c| c.is_dir())?;
        Some(Atalho { nome: nome.into(), caminho: caminho.to_string_lossy().into_owned() })
    })
    .collect()
}

/// Programa e argumentos que abrem `alvo` no gerenciador de arquivos do sistema
fn comando_abrir_pasta(sistema: &str, alvo: &str) -> Option<(&'static str, Vec<String>)> {
    match sistema {
        "windows" => Some(("explorer", vec![alvo.to_string()])),
        "macos" => Some(("open", vec![alvo.to_string()])),
        "linux" => Some(("xdg-open", vec![alvo.to_string()])),
        _ => None,
    }
}

// PREMISSA: ms-settings:privacy (Windows) e o painel "Acesso Total ao Disco" (macOS) são os endereços
// de configurações de privacidade; não foram testados em máquina real. Confirmar com: dono
fn comando_ajustes_privacidade(sistema: &str) -> Option<(&'static str, Vec<String>)> {
    match sistema {
        "windows" => Some(("explorer", vec!["ms-settings:privacy".to_string()])),
        "macos" => Some((
            "open",
            vec!["x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles".to_string()],
        )),
        _ => None,
    }
}

fn executar(comando: Option<(&'static str, Vec<String>)>, falha: &str) -> Result<(), String> {
    let (programa, argumentos) = comando.ok_or_else(|| falha.to_string())?;
    Command::new(programa).args(argumentos).spawn().map(|_| ()).map_err(|e| format!("{falha} ({e})"))
}

/// Abre no gerenciador de arquivos uma pasta já varrida (o usuário só passa o id)
#[tauri::command]
pub fn mostrar_no_explorador(estado: State<EstadoExplorar>, id: usize) -> Result<(), String> {
    let caminho = travar(&estado.varredura)
        .as_ref()
        .and_then(|v| v.caminho(id))
        .ok_or_else(|| "Pasta não encontrada no resultado.".to_string())?;
    executar(
        comando_abrir_pasta(std::env::consts::OS, &caminho.to_string_lossy()),
        "Não foi possível abrir a pasta neste sistema.",
    )
}

#[tauri::command]
pub fn abrir_ajustes_privacidade() -> Result<(), String> {
    executar(
        comando_ajustes_privacidade(std::env::consts::OS),
        "Os ajustes de privacidade não abrem por aqui neste sistema.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disco(montagem: &str, usado: u64) -> (PathBuf, u64) {
        (PathBuf::from(montagem), usado)
    }

    #[test]
    fn usa_o_disco_de_montagem_mais_especifica() {
        let discos = [disco("/", 100), disco("/Volumes/Jogos", 700)];

        assert_eq!(usado_do_disco_da_pasta(Path::new("/Volumes/Jogos/fase1"), &discos), Some(700));
        assert_eq!(usado_do_disco_da_pasta(Path::new("/Users/demo"), &discos), Some(100));
    }

    #[test]
    fn disco_nao_identificado_nao_inventa_percentual() {
        assert_eq!(usado_do_disco_da_pasta(Path::new("/x"), &[]), None);
        assert_eq!(usado_do_disco_da_pasta(Path::new("/Volumes/Outro"), &[disco("/Volumes/Jogos", 1)]), None);
    }

    #[test]
    fn abrir_pasta_so_roda_o_gerenciador_de_arquivos_do_sistema() {
        let (programa, args) = comando_abrir_pasta("windows", "C:\\demo").unwrap();
        assert_eq!((programa, args), ("explorer", vec!["C:\\demo".to_string()]));
        assert_eq!(comando_abrir_pasta("macos", "/demo").unwrap().0, "open");
        assert_eq!(comando_abrir_pasta("linux", "/demo").unwrap().0, "xdg-open");
        assert!(comando_abrir_pasta("plan9", "/demo").is_none());
    }

    #[test]
    fn ajustes_de_privacidade_so_existem_no_windows_e_no_macos() {
        assert_eq!(comando_ajustes_privacidade("windows").unwrap().1, ["ms-settings:privacy"]);
        assert!(comando_ajustes_privacidade("macos").unwrap().1[0].starts_with("x-apple.systempreferences:"));
        assert!(comando_ajustes_privacidade("linux").is_none());
        assert_eq!(
            executar(None, "Não abre aqui."),
            Err("Não abre aqui.".to_string())
        );
    }
}
