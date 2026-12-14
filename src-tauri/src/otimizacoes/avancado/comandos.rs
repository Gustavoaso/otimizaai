//! Commands do Avançado (RN24b). A tela manda o item e a ação para pedir um plano e, depois, só o
//! id do plano; nunca chave, valor ou caminho (D-035). Executar pede administrador (UAC) e usa a
//! trava única das otimizações (D-045): enquanto o UAC espera, nenhuma outra ação roda.

use super::servico::{self, Contexto, Fase, ListaAvancado, PlanoVisivel, Planos, ResultadoAcao};
use super::{elevador_do_sistema, itens::{Acao, ItemAvancado}, registro_da_maquina};
use crate::EstadoColeta;
use crate::otimizacoes::comandos::{EstadoOtimizacoes, Trava, em_segundo_plano};
use crate::otimizacoes::tipos::{So, agora};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Default)]
pub struct EstadoAvancado {
    planos: Planos,
    fase: Mutex<Fase>,
}

/// Horário em que o sistema iniciou, para saber se já reiniciou desde que o item foi aplicado
fn boot_atual() -> i64 {
    sysinfo::System::boot_time() as i64
}

fn com_contexto<T>(app: &AppHandle, f: impl FnOnce(&Contexto) -> T) -> T {
    let estado = app.state::<EstadoAvancado>();
    let reg = registro_da_maquina();
    let elevador = elevador_do_sistema();
    let coleta = app.state::<EstadoColeta>();
    let ctx = Contexto {
        reg: reg.as_ref(),
        elevador: elevador.as_ref(),
        db: &coleta.db,
        planos: &estado.planos,
        fase: &estado.fase,
        so: So::atual(),
        agora: agora(),
        boot_atual: boot_atual(),
    };
    f(&ctx)
}

#[tauri::command]
pub async fn get_avancado(app: AppHandle) -> Result<ListaAvancado, String> {
    em_segundo_plano(move || Ok(com_contexto(&app, servico::listar))).await
}

/// Gera o plano no backend; risco alto volta com `exige_confirmacao` e `confirmado: false`
#[tauri::command]
pub async fn planejar_avancado(app: AppHandle, item: ItemAvancado, acao: Acao) -> Result<PlanoVisivel, String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::planejar(c, item, acao))).await
}

/// A caixa de confirmação do risco alto (padrão "Cancelar"); só o id do plano
#[tauri::command]
pub async fn confirmar_plano_avancado(app: AppHandle, plano_id: String) -> Result<PlanoVisivel, String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::confirmar_plano(c, &plano_id))).await
}

/// Pede o UAC e só diz "aplicado" depois de reler o registro. Fica esperando enquanto o UAC está aberto
#[tauri::command]
pub async fn executar_plano_avancado(app: AppHandle, plano_id: String) -> Result<ResultadoAcao, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        com_contexto(&app, |c| servico::executar(c, &plano_id))
    })
    .await
}

/// A tela consulta enquanto `executar_plano_avancado` espera o UAC
#[tauri::command]
pub fn get_fase_avancado(estado: tauri::State<EstadoAvancado>) -> Fase {
    *estado.fase.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn estado_comeca_ocioso_e_sem_planos() {
        let e = EstadoAvancado::default();
        assert_eq!(*e.fase.lock().unwrap(), Fase::Ocioso);
        assert!(e.planos.lock().unwrap().is_empty());
    }

    #[test]
    fn avancado_usa_a_trava_unica_e_nao_repete_enquanto_espera() {
        let flag = AtomicBool::new(false);
        let esperando = Trava::pegar(&flag).unwrap();
        assert!(Trava::pegar(&flag).is_err(), "segunda ação enquanto a primeira espera o UAC");
        drop(esperando);
        assert!(Trava::pegar(&flag).is_ok());
    }
}
