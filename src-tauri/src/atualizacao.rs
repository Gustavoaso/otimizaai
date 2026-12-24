//! Atualização automática (RN29, D-086). A checagem, o download e a instalação são do
//! `tauri-plugin-updater` (chamado pela tela, com endpoint e chave pública fixos no
//! `tauri.conf.json`). Aqui ficam só: a escolha "verificar automaticamente", a trava de operação em
//! andamento e o reinício.

use crate::historico::db::Db;
use crate::jogos::benchmark::EstadoBenchmark;
use crate::limpeza::comandos::EstadoLimpeza;
use crate::otimizacoes::comandos::EstadoOtimizacoes;
use crate::EstadoColeta;
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager, State};

const CHAVE: &str = "atualizacao_automatica";

/// `automatica`: verificar ao abrir e a cada 6 h. `respondido`: o usuário já escolheu (a pergunta da
/// primeira abertura não volta).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigAtualizacao {
    pub automatica: bool,
    pub respondido: bool,
}

/// Ausente, ilegível ou desconhecido = desligada e sem resposta (RN29.2); nunca impede o app de abrir
pub fn carregar(db: &Db) -> ConfigAtualizacao {
    match db.ler_config(CHAVE).ok().flatten().as_deref() {
        Some("sim") => ConfigAtualizacao { automatica: true, respondido: true },
        Some("nao") => ConfigAtualizacao { automatica: false, respondido: true },
        _ => ConfigAtualizacao { automatica: false, respondido: false },
    }
}

pub fn salvar(db: &Db, automatica: bool) -> Result<ConfigAtualizacao, String> {
    let texto = if automatica { "sim" } else { "nao" };
    db.gravar_configs(&[(CHAVE, texto.to_string())]).map_err(|e| {
        format!("Não foi possível guardar a escolha ({e}). Verifique o espaço em disco e tente de novo.")
    })?;
    Ok(carregar(db))
}

/// O que está rodando e não pode ser interrompido por uma instalação (RN29.6)
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ocupacao {
    pub benchmark: bool,
    pub limpeza: bool,
    /// Otimização, Modo mínimo e ajuste avançado dividem a mesma trava (D-045)
    pub otimizacao: bool,
}

/// Texto para a tela quando algo está em andamento; `None` = pode instalar
pub fn motivo_bloqueio(o: Ocupacao) -> Option<&'static str> {
    if o.benchmark {
        Some("Há uma medição do Benchmark de FPS em andamento. Espere terminar ou cancele, e tente de novo.")
    } else if o.limpeza {
        Some("Há uma limpeza de disco em andamento. Espere terminar e tente de novo.")
    } else if o.otimizacao {
        Some("Há uma otimização em andamento. Espere terminar e tente de novo.")
    } else {
        None
    }
}

fn ocupacao_atual(app: &AppHandle) -> Ocupacao {
    Ocupacao {
        benchmark: app.state::<EstadoBenchmark>().medindo(),
        limpeza: app.state::<EstadoLimpeza>().ocupado(),
        otimizacao: app.state::<EstadoOtimizacoes>().ocupada.load(Ordering::SeqCst),
    }
}

#[tauri::command]
pub fn get_config_atualizacao(estado: State<EstadoColeta>) -> ConfigAtualizacao {
    carregar(&estado.db.lock().unwrap_or_else(|e| e.into_inner()))
}

#[tauri::command]
pub fn salvar_config_atualizacao(estado: State<EstadoColeta>, automatica: bool) -> Result<ConfigAtualizacao, String> {
    salvar(&estado.db.lock().unwrap_or_else(|e| e.into_inner()), automatica)
}

/// Motivo para esperar antes de instalar; `null` = livre (a tela pergunta antes de "Baixar e instalar")
#[tauri::command]
pub fn get_bloqueio_atualizacao(app: AppHandle) -> Option<String> {
    motivo_bloqueio(ocupacao_atual(&app)).map(str::to_string)
}

/// Reinicia o app para concluir a atualização. Recusa com operação em andamento (RN29.6)
#[tauri::command]
pub fn reiniciar_app(app: AppHandle) -> Result<(), String> {
    if let Some(motivo) = motivo_bloqueio(ocupacao_atual(&app)) {
        return Err(motivo.to_string());
    }
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn sem_escolha_fica_desligada_e_sem_resposta() {
        assert_eq!(carregar(&db()), ConfigAtualizacao { automatica: false, respondido: false });
    }

    #[test]
    fn cada_escolha_volta_igual_e_conta_como_respondida() {
        let db = db();
        assert_eq!(salvar(&db, true).unwrap(), ConfigAtualizacao { automatica: true, respondido: true });
        assert_eq!(carregar(&db), ConfigAtualizacao { automatica: true, respondido: true });
        assert_eq!(salvar(&db, false).unwrap(), ConfigAtualizacao { automatica: false, respondido: true });
    }

    #[test]
    fn valor_desconhecido_no_banco_volta_ao_padrao() {
        let db = db();
        db.gravar_configs(&[(CHAVE, "talvez".to_string())]).unwrap();
        assert_eq!(carregar(&db), ConfigAtualizacao { automatica: false, respondido: false });
    }

    #[test]
    fn livre_quando_nada_roda() {
        assert_eq!(motivo_bloqueio(Ocupacao::default()), None);
    }

    #[test]
    fn cada_operacao_em_andamento_bloqueia_com_o_proprio_texto() {
        let b = motivo_bloqueio(Ocupacao { benchmark: true, ..Default::default() }).unwrap();
        let l = motivo_bloqueio(Ocupacao { limpeza: true, ..Default::default() }).unwrap();
        let o = motivo_bloqueio(Ocupacao { otimizacao: true, ..Default::default() }).unwrap();
        assert!(b.contains("Benchmark"));
        assert!(l.contains("limpeza"));
        assert!(o.contains("otimização"));
    }
}
