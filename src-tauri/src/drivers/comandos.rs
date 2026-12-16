//! Command dos drivers (RN24c.1). Não recebe argumento da tela e só lê: nada é baixado, instalado
//! ou alterado, e não precisa de administrador.

use super::regras::{self, DriverBruto, DriverVisivel};
use super::leitura;
use serde::Serialize;
use std::time::Duration;

/// PREMISSA: 10 s bastam para o WMI responder (o quadro aprovado mostra "não respondeu em 10 s");
/// passado isso a tela mostra o erro de leitura em vez de ficar parada.
const LIMITE_LEITURA: Duration = Duration::from_secs(10);

const TERMO_WMI: &str = "Win32_PnPSignedDriver";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum ResultadoDrivers {
    /// A consulta funcionou; a lista pode estar vazia (isso não é erro)
    Lido { drivers: Vec<DriverVisivel> },
    /// Fora do Windows não há o que ler
    SoWindows,
    /// `motivo` é legível; `termo` é o detalhe técnico que a tela mostra em mono
    Erro { motivo: String, termo: String },
}

pub fn montar(leitura: Result<Vec<DriverBruto>, String>) -> ResultadoDrivers {
    match leitura {
        Ok(brutos) => ResultadoDrivers::Lido { drivers: regras::selecionar(brutos) },
        Err(e) => ResultadoDrivers::Erro {
            motivo: "o serviço de gerenciamento do Windows (WMI) devolveu erro. Nada foi alterado.".into(),
            termo: format!("{TERMO_WMI} · {e}"),
        },
    }
}

fn erro(motivo: &str, detalhe: &str) -> ResultadoDrivers {
    ResultadoDrivers::Erro { motivo: motivo.into(), termo: format!("{TERMO_WMI} · {detalhe}") }
}

/// Lê fora da thread da interface e com prazo
#[tauri::command]
pub async fn get_drivers() -> ResultadoDrivers {
    if !cfg!(windows) {
        return ResultadoDrivers::SoWindows;
    }
    let tarefa = tauri::async_runtime::spawn_blocking(leitura::ler);
    match tokio::time::timeout(LIMITE_LEITURA, tarefa).await {
        Ok(Ok(lida)) => montar(lida),
        Ok(Err(_)) => erro("a leitura parou de forma inesperada. Nada foi alterado.", "leitura interrompida"),
        Err(_) => erro("o serviço de gerenciamento do Windows (WMI) não respondeu em 10 s. Nada foi alterado.", "tempo esgotado"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bruto(nome: &str, classe: &str) -> DriverBruto {
        DriverBruto {
            nome: Some(nome.into()),
            fabricante: Some("NVIDIA".into()),
            versao: Some("560.94".into()),
            data: Some("20261021000000.000000+000".into()),
            assinado: Some(true),
            classe: Some(classe.into()),
        }
    }

    #[test]
    fn leitura_ok_vira_lista() {
        let r = montar(Ok(vec![bruto("NVIDIA GeForce RTX 4070", "DISPLAY")]));
        let ResultadoDrivers::Lido { drivers } = r else { panic!("esperava Lido") };
        assert_eq!(drivers.len(), 1);
        assert_eq!(drivers[0].link.as_ref().unwrap().dominio, "nvidia.com");
    }

    #[test]
    fn consulta_que_voltou_sem_itens_nao_e_erro() {
        assert_eq!(montar(Ok(vec![])), ResultadoDrivers::Lido { drivers: vec![] });
        // Só linhas sem versão ou data legível: também vazio, não erro
        let mut ruim = bruto("Placa", "DISPLAY");
        ruim.data = None;
        assert_eq!(montar(Ok(vec![ruim])), ResultadoDrivers::Lido { drivers: vec![] });
    }

    #[test]
    fn falha_do_wmi_vira_erro_com_motivo_e_termo() {
        let ResultadoDrivers::Erro { motivo, termo } = montar(Err("acesso negado".into())) else { panic!("esperava Erro") };
        assert!(motivo.contains("WMI"));
        assert_eq!(termo, "Win32_PnPSignedDriver · acesso negado");
    }

    #[test]
    fn json_para_a_tela_tem_estado_em_snake_case() {
        let json = serde_json::to_value(ResultadoDrivers::SoWindows).unwrap();
        assert_eq!(json, serde_json::json!({ "estado": "so_windows" }));
        let json = serde_json::to_value(montar(Ok(vec![bruto("Placa", "DISPLAY")]))).unwrap();
        assert_eq!(json["estado"], "lido");
        assert_eq!(json["drivers"][0]["categoria"], "video");
        assert_eq!(json["drivers"][0]["data"], "2026-10-21");
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn fora_do_windows_so_diz_que_e_so_windows() {
        assert_eq!(get_drivers().await, ResultadoDrivers::SoWindows);
    }
}
