//! Consultas WMI do Windows numa thread própria (RN11, RN14b). A thread nasce sem COM e o `wmi`
//! 0.18.4 inicia o COM multithread dela (`CoIncrementMTAUsage`); assim a leitura não depende do
//! modo de COM das threads do Tauri/WebView2. A conexão é aberta uma vez e reaproveitada (refeita
//! só depois de um erro). O coletor de 1 s nunca espera o WMI: só lê o último resultado guardado aqui.

use super::cpu_alternativa::UsoWmi;
use super::gpu_uso::{LeituraUso, LEITURA_VELHA};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// PREMISSA: a thread consulta a cada 2,5 s; leitura com mais de 4 intervalos (10 s) está velha
/// (WMI travado ou thread morta) e vira "sem leitura", nunca o último valor como se fosse o atual (RN15)
pub const VALIDADE: Duration = Duration::from_secs(10);

struct Estado {
    gpu: Option<(Instant, LeituraUso)>,
    cpu: Option<(Instant, Result<UsoWmi, String>)>,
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
    let velha = |segundos| LeituraUso {
        uso_pct: None,
        motivo: Some(LEITURA_VELHA),
        detalhe: Some(format!("a última leitura do WMI tem {segundos} s (limite {} s)", VALIDADE.as_secs())),
    };
    validar(&estado().gpu, Instant::now()).map(|r| r.unwrap_or_else(velha))
}

/// Leitura guardada ainda válida em `agora`; `Err(segundos)` se já passou da validade
pub(super) fn validar<T: Clone>(guardada: &Option<(Instant, T)>, agora: Instant) -> Option<Result<T, u64>> {
    let (lida_em, valor) = guardada.as_ref()?;
    let idade = agora.saturating_duration_since(*lida_em);
    Some(if idade > VALIDADE { Err(idade.as_secs()) } else { Ok(valor.clone()) })
}

/// Última leitura do uso da CPU pedida por `pedir_cpu`
pub fn cpu() -> Option<Result<UsoWmi, String>> {
    validar(&estado().cpu, Instant::now()).map(|r| {
        r.unwrap_or_else(|segundos| {
            Err(format!("a última leitura do WMI tem {segundos} s (limite {} s)", VALIDADE.as_secs()))
        })
    })
}

/// Abre a conexão se não houver, roda a consulta e descarta a conexão se algo falhou
/// (a próxima volta abre outra). Genérica na conexão para ser testada fora do Windows
fn com_conexao<C, T>(
    conexao: &mut Option<C>,
    abrir: impl FnOnce() -> Result<C, String>,
    consulta: impl FnOnce(&C) -> Result<T, String>,
) -> Result<T, String> {
    if conexao.is_none() {
        *conexao = Some(abrir()?);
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

/// Erro novo vai ao log uma vez; leitura boa limpa o aviso
#[cfg_attr(not(windows), allow(dead_code))]
fn registrar_resultado(chave: &str, erro: Option<&String>) {
    match erro {
        Some(texto) => super::registro::registrar(chave, texto),
        None => super::registro::limpar(chave),
    }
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
    use super::{com_conexao, estado, registrar_resultado};
    use crate::coleta::cpu_alternativa;
    use crate::coleta::gpu_uso::{self, LinhaEngine};
    use crate::coleta::registro;
    use serde::Deserialize;
    use std::sync::Once;
    use std::time::{Duration, Instant};

    /// PREMISSA: a consulta WMI custa mais que a coleta de 1 s (RN11); 2,5 s é o limite provisório
    const INTERVALO: Duration = Duration::from_millis(2500);

    /// Sobe a thread uma única vez
    pub fn iniciar() {
        static UMA_VEZ: Once = Once::new();
        UMA_VEZ.call_once(|| {
            if let Err(e) = std::thread::Builder::new().name("leitor-wmi".into()).spawn(laco) {
                let texto = format!("thread do leitor WMI não iniciou: {e}");
                registro::registrar("wmi_thread", &texto);
                estado().gpu = Some((Instant::now(), gpu_uso::interpretar(Err(texto))));
            }
        });
    }

    fn laco() {
        let mut conexao: Option<wmi::WMIConnection> = None;
        loop {
            // Pânico numa volta não mata a thread: a conexão é descartada e a próxima volta recomeça
            let volta = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| volta(&mut conexao)));
            if volta.is_err() {
                conexao = None;
                registro::registrar("wmi_thread", "pânico numa volta da leitura WMI; a thread continua");
            }
            std::thread::sleep(INTERVALO);
        }
    }

    fn abrir() -> Result<wmi::WMIConnection, String> {
        wmi::WMIConnection::new().map_err(|e| format!("conexão WMI (ROOT\\CIMV2): {e}"))
    }

    fn volta(conexao: &mut Option<wmi::WMIConnection>) {
        let gpu = com_conexao(conexao, abrir, consultar_gpu);
        registrar_resultado("wmi_gpu", gpu.as_ref().err());
        let leitura = gpu_uso::interpretar(gpu);

        let cpu = if estado().cpu_pedida {
            let cpu = com_conexao(conexao, abrir, consultar_cpu);
            registrar_resultado("wmi_cpu", cpu.as_ref().err());
            Some(cpu)
        } else {
            None
        };

        let agora = Instant::now();
        let mut e = estado();
        e.gpu = Some((agora, leitura));
        // Se a CPU foi desligada durante a consulta, o resultado dela já não vale
        if e.cpu_pedida {
            e.cpu = cpu.map(|c| (agora, c));
        }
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
        estado().cpu = Some((Instant::now(), Ok(UsoWmi { total: 1.0, nucleos: vec![1.0] })));
        assert!(cpu().is_some());

        pedir_cpu(true);
        assert!(cpu().is_some());
        pedir_cpu(false);
        assert!(cpu().is_none());
        assert!(gpu().is_none());
    }

    #[test]
    fn leitura_velha_nao_e_devolvida_como_atual() {
        let t0 = Instant::now();
        let guardada = Some((t0, 95.0_f32));
        assert_eq!(validar(&guardada, t0 + Duration::from_secs(2)), Some(Ok(95.0)));
        assert_eq!(validar(&guardada, t0 + VALIDADE), Some(Ok(95.0)));
        assert_eq!(validar(&guardada, t0 + VALIDADE + Duration::from_secs(1)), Some(Err(11)));
        assert_eq!(validar::<f32>(&None, t0), None);
        assert_eq!(validar(&guardada, t0 - Duration::from_secs(1).min(t0.elapsed())), Some(Ok(95.0)));
    }

    #[test]
    fn conexao_e_reaproveitada_e_descartada_so_apos_erro() {
        let mut conexao: Option<u32> = None;
        let mut aberturas = 0;
        let mut abrir = || {
            aberturas += 1;
            Ok(aberturas)
        };
        assert_eq!(com_conexao(&mut conexao, &mut abrir, |c| Ok(*c)), Ok(1));
        assert_eq!(com_conexao(&mut conexao, &mut abrir, |c| Ok(*c)), Ok(1));
        assert_eq!(com_conexao(&mut conexao, &mut abrir, |_| Err::<u32, _>("falhou".into())), Err("falhou".into()));
        assert!(conexao.is_none());
        assert_eq!(com_conexao(&mut conexao, &mut abrir, |c| Ok(*c)), Ok(2));
    }

    #[test]
    fn falha_ao_abrir_a_conexao_vira_erro_sem_conexao_guardada() {
        let mut conexao: Option<u32> = None;
        let r = com_conexao(&mut conexao, || Err("sem COM".to_string()), |c| Ok(*c));
        assert_eq!(r, Err("sem COM".to_string()));
        assert!(conexao.is_none());
    }
}
