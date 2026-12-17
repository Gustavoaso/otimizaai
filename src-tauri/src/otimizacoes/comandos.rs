//! Commands das Otimizações e do Liberar RAM. A tela só manda ids de listas fechadas que o backend
//! gerou (ajuste, perfil, id de app, PID da última lista); nenhum command aceita caminho, comando
//! ou valor, e nenhum pede administrador (RN24a, D-035). Trabalho de sistema roda fora da thread
//! da interface e uma ação que muda algo por vez.

use super::ajustes::{self, ItemAjuste, ResultadoAjuste};
use super::desfazer::{self, Contexto, ResultadoDesfazer};
use super::inicializacao::{self, ListaInicializacao, Mudanca, ResultadoInicializacao};
use super::perfis::{self, ItemPerfil, Perfil, PerfilId, ResultadoPerfil};
use super::ram::{self, ContextoFechar, ContextoProtecao, Diagnostico, Fase, ListaRam, ProcessosSysinfo, ResultadoFechamento, Visao};
use super::registro::{self, Fechamento, Lote, travar};
use super::sistema;
use super::tipos::{Ajuste, So, agora};
use crate::EstadoColeta;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

pub struct EstadoOtimizacoes {
    /// O que o backend viu na última lista de processos: só PIDs daqui podem ser fechados
    visao: Mutex<Visao>,
    fase: Mutex<Fase>,
    /// Uma ação que muda o sistema por vez (aplicar, desfazer, fechar)
    pub(crate) ocupada: AtomicBool,
}

impl Default for EstadoOtimizacoes {
    fn default() -> Self {
        EstadoOtimizacoes { visao: Mutex::new(Visao::new()), fase: Mutex::new(Fase::Ocioso), ocupada: AtomicBool::new(false) }
    }
}

/// Garante uma ação por vez; solta ao sair de escopo
pub(crate) struct Trava<'a>(&'a AtomicBool);

impl<'a> Trava<'a> {
    pub(crate) fn pegar(flag: &'a AtomicBool) -> Result<Self, String> {
        if flag.swap(true, Ordering::SeqCst) {
            return Err("Já existe uma otimização em andamento. Espere terminar.".into());
        }
        Ok(Trava(flag))
    }
}

impl Drop for Trava<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub(crate) async fn em_segundo_plano<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| format!("A otimização parou de forma inesperada: {e}"))?
}

fn pasta_do_usuario(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().home_dir().map_err(|_| "Não foi possível achar a pasta do usuário.".to_string())
}

fn protecao() -> ContextoProtecao {
    ContextoProtecao { proprio_pid: std::process::id(), raizes_sistema: ram::raizes_sistema(So::atual()) }
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível ler o registro: {e}")
}

// ---- Ajustes e perfis ----

#[tauri::command]
pub async fn get_ajustes(app: AppHandle) -> Result<Vec<ItemAjuste>, String> {
    em_segundo_plano(move || {
        let sis = sistema::do_sistema();
        Ok(ajustes::listar(sis.as_ref(), &app.state::<EstadoColeta>().db, So::atual()))
    })
    .await
}

#[tauri::command]
pub async fn aplicar_ajuste(app: AppHandle, ajuste: Ajuste) -> Result<ResultadoAjuste, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let sis = sistema::do_sistema();
        ajustes::aplicar(sis.as_ref(), &app.state::<EstadoColeta>().db, So::atual(), ajuste, None, agora())
    })
    .await
}

#[tauri::command]
pub fn get_perfis() -> Vec<Perfil> {
    perfis::perfis(So::atual())
}

/// `itens` e `apps` são o que o usuário confirmou; o backend recusa o que não é do perfil
#[tauri::command]
pub async fn aplicar_perfil(app: AppHandle, perfil: PerfilId, itens: Vec<ItemPerfil>, apps: Vec<String>) -> Result<ResultadoPerfil, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let sis = sistema::do_sistema();
        let ini = sistema::inicializacao_do_sistema(&pasta_do_usuario(&app)?);
        let ctx = Contexto { sis: sis.as_ref(), ini: ini.as_ref(), db: &app.state::<EstadoColeta>().db, so: So::atual() };
        perfis::aplicar(&ctx, perfil, &itens, &apps, agora())
    })
    .await
}

// ---- Apps de inicialização ----

#[tauri::command]
pub async fn get_inicializacao(app: AppHandle) -> Result<ListaInicializacao, String> {
    em_segundo_plano(move || inicializacao::listar(sistema::inicializacao_do_sistema(&pasta_do_usuario(&app)?).as_ref())).await
}

#[tauri::command]
pub async fn aplicar_inicializacao(app: AppHandle, mudancas: Vec<Mudanca>) -> Result<ResultadoInicializacao, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let ini = sistema::inicializacao_do_sistema(&pasta_do_usuario(&app)?);
        inicializacao::aplicar(ini.as_ref(), &app.state::<EstadoColeta>().db, &mudancas, None, agora())
    })
    .await
}

// ---- Desfazer e histórico ----

#[tauri::command]
pub async fn desfazer_otimizacao(app: AppHandle, registro_id: i64) -> Result<ResultadoDesfazer, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let sis = sistema::do_sistema();
        let ini = sistema::inicializacao_do_sistema(&pasta_do_usuario(&app)?);
        let ctx = Contexto { sis: sis.as_ref(), ini: ini.as_ref(), db: &app.state::<EstadoColeta>().db, so: So::atual() };
        desfazer::desfazer_registro(&ctx, registro_id)
    })
    .await
}

/// "Desfazer os 3" e "Desfazer o perfil"
#[tauri::command]
pub async fn desfazer_lote_otimizacao(app: AppHandle, lote_id: i64) -> Result<ResultadoDesfazer, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let sis = sistema::do_sistema();
        let ini = sistema::inicializacao_do_sistema(&pasta_do_usuario(&app)?);
        let ctx = Contexto { sis: sis.as_ref(), ini: ini.as_ref(), db: &app.state::<EstadoColeta>().db, so: So::atual() };
        desfazer::desfazer_lote(&ctx, lote_id)
    })
    .await
}

#[tauri::command]
pub fn get_historico_otimizacoes(estado: tauri::State<EstadoColeta>) -> Result<Vec<Lote>, String> {
    registro::historico(&travar(&estado.db), agora()).map_err(erro_db)
}

#[tauri::command]
pub fn get_historico_fechamentos(estado: tauri::State<EstadoColeta>) -> Result<Vec<Fechamento>, String> {
    registro::historico_fechamentos(&travar(&estado.db), agora()).map_err(erro_db)
}

// ---- Liberar RAM ----

/// Mede a RAM livre, lista os programas e guarda o que viu para a revalidação ao fechar
#[tauri::command]
pub async fn get_lista_ram(app: AppHandle) -> Result<ListaRam, String> {
    em_segundo_plano(move || {
        let (lista, visao) = ram::listar(&ProcessosSysinfo, &protecao(), agora())?;
        *travar_estado(&app.state::<EstadoOtimizacoes>().visao) = visao;
        Ok(lista)
    })
    .await
}

/// Só leitura (D-072): o Diagnóstico mostra os maiores consumidores sem mexer na `visao`, então
/// não vira lista válida para `fechar_programas`. Por isso não recebe o estado.
#[tauri::command]
pub async fn get_consumidores_ram() -> Result<ListaRam, String> {
    em_segundo_plano(|| consultar_ram(&ProcessosSysinfo, &protecao(), agora())).await
}

fn consultar_ram(proc: &dyn ram::Processos, prot: &ram::ContextoProtecao, agora: i64) -> Result<ListaRam, String> {
    ram::consultar(proc, prot, agora)
}

fn travar_estado<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Aviso fixo na tela: "pode perder trabalho não salvo" (RN24a.4). Só PIDs da última lista
#[tauri::command]
pub async fn fechar_programas(app: AppHandle, pids: Vec<u32>) -> Result<ResultadoFechamento, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        let vistos = travar_estado(&estado.visao).clone();
        let prot = protecao();
        // `ram::fechar` atualiza a fase; `get_fase_ram` lê a mesma
        let ctx = ContextoFechar { proc: &ProcessosSysinfo, db: &app.state::<EstadoColeta>().db, fase: &estado.fase, protecao: &prot, agora: agora() };
        ram::fechar(&ctx, &vistos, &pids)
    })
    .await
}

/// Em que ponto está o fechamento (fechando, esperando, medindo): a tela consulta enquanto o command roda
#[tauri::command]
pub fn get_fase_ram(estado: tauri::State<EstadoOtimizacoes>) -> Fase {
    *travar_estado(&estado.fase)
}

#[tauri::command]
pub async fn reabrir_programa(app: AppHandle, item_id: i64) -> Result<(), String> {
    em_segundo_plano(move || ram::reabrir(&ProcessosSysinfo, &app.state::<EstadoColeta>().db, &protecao(), item_id)).await
}

/// Só leitura (RN24a.6)
#[tauri::command]
pub async fn get_diagnostico_memoria() -> Result<Diagnostico, String> {
    em_segundo_plano(|| ram::diagnostico(&ProcessosSysinfo, &protecao())).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_uma_acao_por_vez_e_solta_ao_terminar() {
        let flag = AtomicBool::new(false);
        let primeira = Trava::pegar(&flag).unwrap();
        assert!(Trava::pegar(&flag).is_err());
        drop(primeira);
        assert!(Trava::pegar(&flag).is_ok());
    }

    struct Um;
    impl ram::Processos for Um {
        fn listar(&self) -> Result<Vec<ram::Proc>, String> {
            Ok(vec![ram::Proc { pid: 7, pai: Some(1), nome: "app-exemplo".into(), exe: Some("/opt/app-exemplo".into()), inicio: 1, bytes: 500 * 1024 * 1024 }])
        }
        fn memoria(&self) -> Result<ram::Memoria, String> {
            Ok(ram::Memoria { total: 1 << 34, disponivel: 1 << 33, livre: 1 << 32 })
        }
        fn encerrar(&self, _: u32, _: u64) -> Result<(), ram::ErroEncerrar> {
            panic!("leitura não encerra processo")
        }
        fn esperar(&self, _: u64) {}
        fn abrir(&self, _: &str) -> Result<(), String> {
            panic!("leitura não abre programa")
        }
    }

    #[test]
    fn consultar_devolve_a_lista_sem_alterar_a_visao() {
        let e = EstadoOtimizacoes::default();
        let prot = ram::ContextoProtecao { proprio_pid: 0, raizes_sistema: vec![] };
        let lista = consultar_ram(&Um, &prot, 1).unwrap();
        assert_eq!(lista.grupos.len(), 1);
        assert!(travar_estado(&e.visao).is_empty(), "a consulta do Diagnóstico não autoriza fechar nada");
    }

    #[test]
    fn estado_comeca_ocioso_e_sem_lista() {
        let e = EstadoOtimizacoes::default();
        assert_eq!(*travar_estado(&e.fase), Fase::Ocioso);
        assert!(travar_estado(&e.visao).is_empty(), "sem lista, nenhum PID pode ser fechado");
    }
}
