//! Commands do Modo mínimo (RN24d). A tela manda só ids da lista fechada (`ItemMinimo`: um id fora
//! dela nem chega a virar valor) e, depois, o id do plano; nunca nome de serviço, chave ou valor
//! (D-035, RN27). Executar pede administrador (UAC) e usa a trava única das otimizações (D-045).

use super::{elevador_do_sistema, servicos_do_sistema};
use super::itens::ItemMinimo;
use super::servico::{self, Contexto, Fase, ListaModoMinimo, PlanoVisivel, Planos, ResultadoAcao};
use crate::EstadoColeta;
use crate::otimizacoes::avancado::registro_da_maquina;
use crate::otimizacoes::comandos::{EstadoOtimizacoes, Trava, em_segundo_plano};
use crate::otimizacoes::tipos::{So, agora};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[derive(Default)]
pub struct EstadoModoMinimo {
    planos: Planos,
    fase: Mutex<Fase>,
}

fn com_contexto<T>(app: &AppHandle, f: impl FnOnce(&Contexto) -> T) -> T {
    let estado = app.state::<EstadoModoMinimo>();
    let reg = registro_da_maquina();
    let elevador = elevador_do_sistema();
    let servicos = servicos_do_sistema();
    let coleta = app.state::<EstadoColeta>();
    let ctx = Contexto {
        reg: reg.as_ref(),
        elevador: elevador.as_ref(),
        servicos: servicos.as_ref(),
        db: &coleta.db,
        planos: &estado.planos,
        fase: &estado.fase,
        so: So::atual(),
        agora: agora(),
        boot_atual: sysinfo::System::boot_time() as i64,
    };
    f(&ctx)
}

/// Itens, `Start` atual de cada serviço e se há item já aplicado (só leitura)
#[tauri::command]
pub async fn get_modo_minimo(app: AppHandle) -> Result<ListaModoMinimo, String> {
    em_segundo_plano(move || Ok(com_contexto(&app, servico::listar))).await
}

/// Plano da lista escolhida: o que será desligado e o que se perde (a confirmação mostra isto).
/// `juntar_svchost` = o ajuste `SvcHostSplitDisable` marcado (RN24d.6); ausente = desmarcado
#[tauri::command]
pub async fn planejar_modo_minimo(app: AppHandle, itens: Vec<ItemMinimo>, juntar_svchost: Option<bool>) -> Result<PlanoVisivel, String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::planejar_aplicar(c, &itens, juntar_svchost.unwrap_or(false)))).await
}

/// Plano do Desfazer: restaura tudo o que o Modo mínimo aplicou
#[tauri::command]
pub async fn planejar_desfazer_modo_minimo(app: AppHandle) -> Result<PlanoVisivel, String> {
    em_segundo_plano(move || com_contexto(&app, servico::planejar_desfazer)).await
}

/// A confirmação (caixa com "Cancelar" como padrão); sem ela o plano não executa
#[tauri::command]
pub async fn confirmar_plano_modo_minimo(app: AppHandle, plano_id: String) -> Result<(), String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::confirmar_plano(c, &plano_id))).await
}

/// Pede o UAC e só diz "aplicado" depois de reler o registro. Fica esperando enquanto o UAC está aberto
#[tauri::command]
pub async fn executar_plano_modo_minimo(app: AppHandle, plano_id: String) -> Result<ResultadoAcao, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoOtimizacoes>();
        let _trava = Trava::pegar(&estado.ocupada)?;
        com_contexto(&app, |c| servico::executar(c, &plano_id))
    })
    .await
}

/// A tela consulta enquanto `executar_plano_modo_minimo` espera o UAC
#[tauri::command]
pub fn get_fase_modo_minimo(estado: tauri::State<EstadoModoMinimo>) -> Fase {
    *estado.fase.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn estado_comeca_ocioso_e_sem_planos() {
        let e = EstadoModoMinimo::default();
        assert_eq!(*e.fase.lock().unwrap(), Fase::Ocioso);
        assert!(e.planos.lock().unwrap().is_empty());
    }

    #[test]
    fn usa_a_trava_unica_e_nao_repete_enquanto_espera() {
        let flag = AtomicBool::new(false);
        let esperando = Trava::pegar(&flag).unwrap();
        assert!(Trava::pegar(&flag).is_err(), "segunda ação enquanto a primeira espera o UAC");
        drop(esperando);
        assert!(Trava::pegar(&flag).is_ok());
    }

    #[test]
    fn a_tela_nao_consegue_mandar_servico_fora_da_lista() {
        // O argumento do command é `Vec<ItemMinimo>`: o serde recusa antes de o backend ver o texto
        assert!(serde_json::from_str::<Vec<ItemMinimo>>(r#"["fax","WinDefend"]"#).is_err());
        assert!(serde_json::from_str::<Vec<ItemMinimo>>(r#"["fax","xbox"]"#).is_ok());
    }
}
