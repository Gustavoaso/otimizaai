//! Leitura do pagefile pelo WMI, sem administrador. Só existe no Windows; nunca foi compilada no
//! Linux: precisa de conferência numa VM Windows (RN24c.5).

use super::regras::{LeitorPagefile, PagefileBruto};

pub struct LeitorWindows;

#[cfg(windows)]
impl LeitorPagefile for LeitorWindows {
    fn ler(&self) -> Result<PagefileBruto, String> {
        use super::regras::ArquivoBruto;
        use serde::Deserialize;
        // PREMISSA: Win32_PageFileUsage expõe AllocatedBaseSize (tamanho em MB) e PeakUsage (pico em MB
        // desde a última inicialização do Windows); Win32_ComputerSystem expõe AutomaticManagedPagefile
        // (bool, verdadeiro quando o sistema gerencia o tamanho). Vale no Windows 10 e no 11; conferir numa VM.
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Uso {
            allocated_base_size: Option<u32>,
            peak_usage: Option<u32>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Sistema {
            automatic_managed_pagefile: Option<bool>,
        }
        let con = wmi::WMIConnection::new().map_err(|e| e.to_string())?;
        let usos: Vec<Uso> = con.raw_query("SELECT AllocatedBaseSize, PeakUsage FROM Win32_PageFileUsage").map_err(|e| e.to_string())?;
        let sistemas: Vec<Sistema> = con.raw_query("SELECT AutomaticManagedPagefile FROM Win32_ComputerSystem").map_err(|e| e.to_string())?;
        // Linha sem os dois números não entra na soma (melhor faltar do que inventar)
        let arquivos = usos
            .into_iter()
            .filter_map(|u| Some(ArquivoBruto { tamanho_mb: u64::from(u.allocated_base_size?), pico_mb: u64::from(u.peak_usage?) }))
            .collect();
        Ok(PagefileBruto { arquivos, gerenciado: sistemas.into_iter().next().and_then(|s| s.automatic_managed_pagefile) })
    }
}

#[cfg(not(windows))]
impl LeitorPagefile for LeitorWindows {
    fn ler(&self) -> Result<PagefileBruto, String> {
        Err("A leitura do pagefile só existe no Windows.".to_string())
    }
}
