//! Commands do DNS (RN24c.2). A tela manda só o GUID do adaptador (devolvido pela própria lista) e
//! um servidor da lista fechada; nunca endereço, comando ou caminho (D-035). `trocar_dns` valida e
//! devolve na hora; a espera do UAC e a contagem de 60 s rodam numa tarefa em segundo plano e a tela
//! acompanha por `get_dns`. A checagem e a gravação da sessão acontecem no mesmo lock, dentro de
//! `servico::reservar`, sem `await` no meio.

use super::elevado::Canal;
use super::servico::{self, Contexto, EstadoDns, ListaDns};
use super::{elevador_do_sistema, leitor_do_sistema};
use crate::EstadoColeta;
use crate::otimizacoes::comandos::em_segundo_plano;
use crate::otimizacoes::tipos::{So, agora};
use tauri::{AppHandle, Manager};

fn com_contexto<T>(app: &AppHandle, f: impl FnOnce(&Contexto) -> T) -> T {
    let estado = app.state::<EstadoDns>();
    let leitor = leitor_do_sistema();
    let elevador = elevador_do_sistema();
    let canal = Canal::do_sistema();
    let coleta = app.state::<EstadoColeta>();
    let ctx = Contexto { leitor: leitor.as_ref(), elevador: elevador.as_ref(), canal: &canal, db: &coleta.db, estado: estado.inner(), so: So::atual(), agora: agora() };
    f(&ctx)
}

#[tauri::command]
pub async fn get_dns(app: AppHandle) -> Result<ListaDns, String> {
    em_segundo_plano(move || Ok(com_contexto(&app, servico::listar))).await
}

/// Começa a troca; o UAC e a contagem seguem em segundo plano
#[tauri::command]
pub async fn trocar_dns(app: AppHandle, adaptador: String, servidor: String) -> Result<(), String> {
    let por_dentro = app.clone();
    let sessao = em_segundo_plano(move || com_contexto(&app, |c| servico::iniciar_aplicar(c, &adaptador, &servidor))).await?;
    acompanhar_em_segundo_plano(por_dentro, sessao);
    Ok(())
}

/// Desfaz: restaura o valor anterior, também com administrador
#[tauri::command]
pub async fn desfazer_dns(app: AppHandle, adaptador: String) -> Result<(), String> {
    let por_dentro = app.clone();
    let sessao = em_segundo_plano(move || com_contexto(&app, |c| servico::iniciar_desfazer(c, &adaptador))).await?;
    acompanhar_em_segundo_plano(por_dentro, sessao);
    Ok(())
}

fn acompanhar_em_segundo_plano(app: AppHandle, sessao: servico::Sessao) {
    // Sem esperar o resultado: a tela lê o fim por `get_dns`
    drop(tauri::async_runtime::spawn_blocking(move || com_contexto(&app, |c| servico::acompanhar(c, &sessao))));
}

#[tauri::command]
pub async fn manter_dns(app: AppHandle, adaptador: String) -> Result<(), String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::manter(c, &adaptador))).await
}

#[tauri::command]
pub async fn voltar_dns(app: AppHandle, adaptador: String) -> Result<(), String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::voltar_agora(c, &adaptador))).await
}

#[tauri::command]
pub async fn dispensar_dns(app: AppHandle, adaptador: String) -> Result<(), String> {
    em_segundo_plano(move || com_contexto(&app, |c| servico::dispensar(c, &adaptador))).await
}
