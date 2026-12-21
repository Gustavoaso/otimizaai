//! Consultas WMI do Windows numa thread própria (RN11, RN14b). A thread nasce sem COM e o `wmi`
//! 0.18.4 inicia o COM multithread dela (`CoIncrementMTAUsage`); assim a leitura não depende do
//! modo de COM das threads do Tauri/WebView2. A conexão é aberta uma vez e reaproveitada (refeita
//! só depois de um erro). O coletor de 1 s nunca espera o WMI: só lê o último resultado guardado aqui.

use super::cpu_alternativa::UsoWmi;
use super::gpu_uso::LeituraUso;
use std::sync::{Mutex, MutexGuard};

struct Estado {
    gpu: Option<LeituraUso>,
    cpu: Option<Result<UsoWmi, String>>,
    /// A CPU só é consultada depois que o `sysinfo` falhou (ver `cpu_alternativa`)
    cpu_pedida: bool,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado { gpu: None, cpu: None, cpu_pedida: false });

fn estado() -> MutexGuard<'static, Estado> {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner())
}

/// Última leitura do uso da GPU (`None` = a thread ainda não terminou a primeira consulta)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn gpu() -> Option<LeituraUso> {
    estado().gpu.clone()
}

/// Última leitura do uso da CPU pedida por `pedir_cpu`
pub fn cpu() -> Option<Result<UsoWmi, String>> {
    estado().cpu.clone()
}

/// Liga ou desliga a consulta do uso da CPU. Desligada, o resultado antigo é descartado
pub fn pedir_cpu(pedir: bool) {
    let mut e = estado();
    e.cpu_pedida = pedir;
    if !pedir {
        e.cpu = None;
    }
}

#[cfg(windows)]
pub use windows_impl::iniciar;

#[cfg(windows)]
mod windows_impl {
    use super::estado;
    use crate::coleta::cpu_alternativa;
    use crate::coleta::gpu_uso::{self, LinhaEngine};
    use crate::coleta::registro;
    use serde::Deserialize;
    use std::sync::Once;
    use std::time::Duration;

    /// PREMISSA: a consulta WMI custa mais que a coleta de 1 s (RN11); 2,5 s é o limite provisório
    const INTERVALO: Duration = Duration::from_millis(2500);

    /// Sobe a thread uma única vez
    pub fn iniciar() {
        static UMA_VEZ: Once = Once::new();
        UMA_VEZ.call_once(|| {
            if let Err(e) = std::thread::Builder::new().name("leitor-wmi".into()).spawn(laco) {
                let texto = format!("thread do leitor WMI não iniciou: {e}");
                registro::registrar("wmi_thread", &texto);
                estado().gpu = Some(gpu_uso::interpretar(Err(texto)));
            }
        });
    }

    fn laco() {
        let mut conexao: Option<wmi::WMIConnection> = None;
        loop {
            let gpu = com_conexao(&mut conexao, consultar_gpu);
            registrar_resultado("wmi_gpu", gpu.as_ref().err());
            let leitura = gpu_uso::interpretar(gpu);

            let cpu = if estado().cpu_pedida {
                let cpu = com_conexao(&mut conexao, consultar_cpu);
                registrar_resultado("wmi_cpu", cpu.as_ref().err());
                Some(cpu)
            } else {
                None
            };

            {
                let mut e = estado();
                e.gpu = Some(leitura);
                // Se a CPU foi desligada durante a consulta, o resultado dela já não vale
                if e.cpu_pedida {
                    e.cpu = cpu;
                }
            }
            std::thread::sleep(INTERVALO);
        }
    }

    /// Erro novo vai ao log uma vez; leitura boa limpa o aviso
    fn registrar_resultado(chave: &str, erro: Option<&String>) {
        match erro {
            Some(texto) => registro::registrar(chave, texto),
            None => registro::limpar(chave),
        }
    }

    /// Abre a conexão (`ROOT\CIMV2`) se não houver, roda a consulta e descarta a conexão se algo falhou
    fn com_conexao<T>(
        conexao: &mut Option<wmi::WMIConnection>,
        consulta: impl FnOnce(&wmi::WMIConnection) -> Result<T, String>,
    ) -> Result<T, String> {
        if conexao.is_none() {
            *conexao = Some(wmi::WMIConnection::new().map_err(|e| format!("conexão WMI (ROOT\\CIMV2): {e}"))?);
        }
        let resultado = match conexao.as_ref() {
            Some(con) => consulta(con),
            None => Err("conexão WMI ausente".to_string()),
        };
        if resultado.is_err() {
            *conexao = None;
        }
        resultado
    }

    fn consultar_gpu(con: &wmi::WMIConnection) -> Result<Vec<LinhaEngine>, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Engine {
            name: Option<String>,
            utilization_percentage: Option<u64>,
        }
        let linhas: Vec<Engine> = con
            .raw_query(
                "SELECT Name, UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine",
            )
            .map_err(|e| format!("consulta GPUEngine: {e}"))?;
        Ok(gpu_uso::linhas_validas(linhas.into_iter().map(|e| (e.name, e.utilization_percentage)).collect()))
    }

    fn consultar_cpu(con: &wmi::WMIConnection) -> Result<cpu_alternativa::UsoWmi, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Nucleo {
            name: Option<String>,
            percent_processor_time: Option<u64>,
        }
        let linhas: Vec<Nucleo> = con
            .raw_query("SELECT Name, PercentProcessorTime FROM Win32_PerfFormattedData_PerfOS_Processor")
            .map_err(|e| format!("consulta Processor: {e}"))?;
        let linhas: Vec<(String, Option<u64>)> =
            linhas.into_iter().filter_map(|n| Some((n.name?, n.percent_processor_time))).collect();
        cpu_alternativa::interpretar(&linhas)
    }
}

#[cfg(not(windows))]
pub fn iniciar() {}

#[cfg(test)]
mod tests {
    use super::*;

    // O estado é global: um só teste mexe nele, para não brigar com outros em paralelo
    #[test]
    fn pedir_cpu_desligado_descarta_a_leitura_antiga() {
        estado().cpu = Some(Ok(UsoWmi { total: 1.0, nucleos: vec![1.0] }));
        assert!(cpu().is_some());

        pedir_cpu(true);
        assert!(cpu().is_some());
        pedir_cpu(false);
        assert!(cpu().is_none());
        assert!(gpu().is_none());
    }
}
