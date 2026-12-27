//! Commands da Limpeza. A tela só recebe o plano e devolve ids dele (D-035); nenhum command
//! aceita caminho, e nenhum pede administrador (RN23b.5). Trabalho de disco roda fora da thread
//! da interface.

use super::alvos::{Ambiente, So, do_so};
use super::automatica::{self, AgoraLocal, AvisoLimpeza, ConfigAutomatica};
use super::execucao::{self, Contexto, EVENTO_PROGRESSO, ProgressoLimpeza, ResultadoDesfazer, ResultadoLimpeza, sem_progresso};
use super::lixeira;
use super::plano;
use super::registro::{self, RegistroLimpeza};
use super::regras::RAIZES_SISTEMA;
use super::tipos::Plano;
use crate::EstadoColeta;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

#[derive(Default)]
pub struct EstadoLimpeza {
    /// Último plano gerado: é o único lugar de onde os ids são resolvidos
    plano: Mutex<Option<Plano>>,
    /// Uma ação de apagar ou restaurar por vez
    ocupada: AtomicBool,
    /// Uma verificação do aviso semanal por vez (a varredura pode passar de 60 s)
    verificando_aviso: AtomicBool,
}

pub fn agora() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl EstadoLimpeza {
    /// Apagar ou restaurar em andamento (a atualização espera, RN29.6)
    pub fn ocupado(&self) -> bool {
        self.ocupada.load(std::sync::atomic::Ordering::SeqCst)
    }
}

pub(super) fn travar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn ambiente(app: &AppHandle) -> Result<Ambiente, String> {
    let pastas = app.path();
    let home = pastas.home_dir().map_err(|_| "Não foi possível achar a pasta do usuário.".to_string())?;
    let downloads = pastas.download_dir().unwrap_or_else(|_| home.join("Downloads"));
    Ok(Ambiente {
        so: So::atual(),
        home,
        downloads,
        temporarios: Some(std::env::temp_dir()),
        dados_locais: pastas.local_data_dir().ok(),
    })
}

/// Garante uma ação por vez; solta ao sair de escopo
pub(super) struct Trava<'a>(&'a AtomicBool);

impl<'a> Trava<'a> {
    pub(super) fn pegar(flag: &'a AtomicBool) -> Result<Self, String> {
        if flag.swap(true, Ordering::SeqCst) {
            return Err("Já existe uma limpeza em andamento.".into());
        }
        Ok(Trava(flag))
    }
}

impl Drop for Trava<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

async fn em_segundo_plano<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("A limpeza parou de forma inesperada: {e}"))?
}

/// Analisa o disco (só leitura) e guarda o plano; a tela escolhe itens por id
#[tauri::command]
pub async fn gerar_plano_limpeza(app: AppHandle) -> Result<Plano, String> {
    em_segundo_plano(move || {
        let lixeira = lixeira::do_sistema();
        let alvos = do_so(&ambiente(&app)?);
        let plano = plano::gerar(&alvos, RAIZES_SISTEMA, agora(), Some(lixeira.as_ref()));
        *travar(&app.state::<EstadoLimpeza>().plano) = Some(plano.clone());
        Ok(plano)
    })
    .await
}

fn plano_atual(app: &AppHandle) -> Result<Plano, String> {
    travar(&app.state::<EstadoLimpeza>().plano).clone().ok_or_else(|| "Analise o disco antes de limpar.".to_string())
}

#[tauri::command]
pub async fn executar_limpeza(app: AppHandle, ids: Vec<u32>) -> Result<ResultadoLimpeza, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoLimpeza>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let plano = plano_atual(&app)?;
        let lixeira = lixeira::do_sistema();
        let coleta = app.state::<EstadoColeta>();
        // Se o evento não chegar à tela, a limpeza segue: o resultado final vem na resposta do command
        let avisar = |p: ProgressoLimpeza| {
            let _ = app.emit(EVENTO_PROGRESSO, p);
        };
        let ctx = Contexto { db: &coleta.db, lixeira: lixeira.as_ref(), raizes_sistema: RAIZES_SISTEMA, agora: agora(), ao_progredir: &avisar };
        execucao::executar(&ctx, &plano, &ids)
    })
    .await
}

#[tauri::command]
pub async fn desfazer_limpeza(app: AppHandle, limpeza_id: i64) -> Result<ResultadoDesfazer, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoLimpeza>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let lixeira = lixeira::do_sistema();
        let coleta = app.state::<EstadoColeta>();
        let ctx = Contexto { db: &coleta.db, lixeira: lixeira.as_ref(), raizes_sistema: RAIZES_SISTEMA, agora: agora(), ao_progredir: &sem_progresso };
        execucao::desfazer(&ctx, limpeza_id)
    })
    .await
}

/// `confirmado` é a caixa extra da tela (RN23b.8); sem ela o backend recusa
#[tauri::command]
pub async fn apagar_de_vez_limpeza(app: AppHandle, ids: Vec<u32>, confirmado: bool) -> Result<ResultadoLimpeza, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoLimpeza>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let plano = plano_atual(&app)?;
        let lixeira = lixeira::do_sistema();
        let coleta = app.state::<EstadoColeta>();
        // Se o evento não chegar à tela, a limpeza segue: o resultado final vem na resposta do command
        let avisar = |p: ProgressoLimpeza| {
            let _ = app.emit(EVENTO_PROGRESSO, p);
        };
        let ctx = Contexto { db: &coleta.db, lixeira: lixeira.as_ref(), raizes_sistema: RAIZES_SISTEMA, agora: agora(), ao_progredir: &avisar };
        execucao::apagar_de_vez(&ctx, &plano, &ids, confirmado)
    })
    .await
}

#[tauri::command]
pub fn get_historico_limpeza(estado: tauri::State<EstadoColeta>) -> Result<Vec<RegistroLimpeza>, String> {
    registro::historico(&travar(&estado.db), agora()).map_err(|e| format!("Não foi possível ler o histórico: {e}"))
}

#[tauri::command]
pub fn get_config_limpeza_automatica(estado: tauri::State<EstadoColeta>) -> ConfigAutomatica {
    automatica::carregar(&travar(&estado.db))
}

#[tauri::command]
pub fn salvar_config_limpeza_automatica(
    estado: tauri::State<EstadoColeta>,
    config: ConfigAutomatica,
) -> Result<ConfigAutomatica, String> {
    automatica::salvar(&travar(&estado.db), &config)?;
    Ok(config)
}

/// Quem tem a hora local (a interface) chama de tempos em tempos. Só age no sábado a partir das
/// 10:00, uma vez por dia: soma os itens Alta e, se passar do limite, notifica (RN23b.9).
#[tauri::command]
pub async fn verificar_aviso_limpeza(app: AppHandle, agora_local: AgoraLocal) -> Result<Option<AvisoLimpeza>, String> {
    em_segundo_plano(move || {
        let coleta = app.state::<EstadoColeta>();
        let estado = app.state::<EstadoLimpeza>();
        let aviso = automatica::verificar(&coleta.db, &estado.verificando_aviso, &agora_local, || {
            // Só soma: a lista não é montada nem guardada
            let alvos = do_so(&ambiente(&app)?);
            Ok(plano::gerar(&alvos, RAIZES_SISTEMA, agora(), None).bytes_alta)
        })?;
        if let Some(a) = &aviso {
            // Falha ao enviar não derruba nada (como em RN17)
            let _ = app.notification().builder().title(&a.titulo).body(&a.texto).show();
        }
        Ok(aviso)
    })
    .await
}
