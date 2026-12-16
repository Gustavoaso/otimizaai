//! Command do pagefile (RN24c.3). Não recebe argumento da tela e só lê: nada é alterado e não
//! precisa de administrador.

use super::leitura::LeitorWindows;
use super::regras::{self, LeitorPagefile, PagefileVisivel};
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;

/// PREMISSA: 10 s bastam para o WMI responder (mesmo prazo dos drivers); passado isso a tela mostra o erro
const LIMITE_LEITURA: Duration = Duration::from_secs(10);

const TERMO_WMI: &str = "Win32_PageFileUsage";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum ResultadoPagefile {
    Lido { pagefile: PagefileVisivel },
    /// Fora do Windows não há o que ler
    SoWindows,
    /// `motivo` é legível; `termo` é o detalhe técnico que a tela mostra em mono
    Erro { motivo: String, termo: String },
}

pub fn montar(leitor: &dyn LeitorPagefile) -> ResultadoPagefile {
    match leitor.ler() {
        Ok(bruto) => ResultadoPagefile::Lido { pagefile: regras::visivel(bruto) },
        Err(e) => ResultadoPagefile::Erro {
            motivo: "o serviço de gerenciamento do Windows (WMI) devolveu erro. Nada foi alterado.".into(),
            termo: format!("{TERMO_WMI} · {e}"),
        },
    }
}

fn erro(motivo: &str, detalhe: &str) -> ResultadoPagefile {
    ResultadoPagefile::Erro { motivo: motivo.into(), termo: format!("{TERMO_WMI} · {detalhe}") }
}

/// Lê fora da thread da interface e com prazo
#[tauri::command]
pub async fn get_pagefile() -> ResultadoPagefile {
    if !cfg!(windows) {
        return ResultadoPagefile::SoWindows;
    }
    let leitor: Arc<dyn LeitorPagefile> = Arc::new(LeitorWindows);
    let tarefa = tauri::async_runtime::spawn_blocking(move || montar(leitor.as_ref()));
    match tokio::time::timeout(LIMITE_LEITURA, tarefa).await {
        Ok(Ok(resultado)) => resultado,
        Ok(Err(_)) => erro("a leitura parou de forma inesperada. Nada foi alterado.", "leitura interrompida"),
        Err(_) => erro("o serviço de gerenciamento do Windows (WMI) não respondeu em 10 s. Nada foi alterado.", "tempo esgotado"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pagefile::regras::{ArquivoBruto, PagefileBruto};

    struct Falso(Result<PagefileBruto, String>);
    impl LeitorPagefile for Falso {
        fn ler(&self) -> Result<PagefileBruto, String> {
            self.0.clone()
        }
    }

    fn lido(tamanho_mb: u64, pico_mb: u64, gerenciado: bool) -> Falso {
        Falso(Ok(PagefileBruto { arquivos: vec![ArquivoBruto { tamanho_mb, pico_mb }], gerenciado: Some(gerenciado) }))
    }

    #[test]
    fn leitura_ok_gerenciado() {
        let ResultadoPagefile::Lido { pagefile } = montar(&lido(8192, 3482, true)) else { panic!("esperava Lido") };
        assert_eq!((pagefile.tamanho_mb, pagefile.pico_mb, pagefile.gerenciado), (8192, 3482, Some(true)));
    }

    #[test]
    fn leitura_ok_tamanho_fixo() {
        let ResultadoPagefile::Lido { pagefile } = montar(&lido(4096, 4000, false)) else { panic!("esperava Lido") };
        assert_eq!(pagefile.gerenciado, Some(false));
    }

    #[test]
    fn falha_do_wmi_vira_erro_com_motivo_e_termo() {
        let ResultadoPagefile::Erro { motivo, termo } = montar(&Falso(Err("acesso negado".into()))) else { panic!("esperava Erro") };
        assert!(motivo.contains("WMI") && motivo.contains("Nada foi alterado"));
        assert_eq!(termo, "Win32_PageFileUsage · acesso negado");
    }

    #[test]
    fn json_para_a_tela_tem_estado_em_snake_case() {
        assert_eq!(serde_json::to_value(ResultadoPagefile::SoWindows).unwrap(), serde_json::json!({ "estado": "so_windows" }));
        let json = serde_json::to_value(montar(&lido(8192, 4096, true))).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "estado": "lido", "pagefile": { "tamanho_mb": 8192, "pico_mb": 4096, "gerenciado": true, "percentual_pico": 50 } })
        );
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn fora_do_windows_so_diz_que_e_so_windows() {
        assert_eq!(get_pagefile().await, ResultadoPagefile::SoWindows);
    }

    #[cfg(not(windows))]
    #[test]
    fn leitor_real_fora_do_windows_devolve_erro() {
        assert!(LeitorWindows.ler().is_err());
    }
}
