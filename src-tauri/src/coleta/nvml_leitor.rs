//! GPU NVIDIA no Windows pela NVML (D-077, RN14f): temperatura, uso, VRAM e nome, sem administrador.
//! A crate `nvml-wrapper` carrega `nvml.dll` (instalada com o driver) em tempo de execução; sem a
//! DLL ou sem placa NVIDIA a leitura vira "sem leitura" com motivo `sem_nvidia`, nunca erro nem pânico.
//! Como no WMI (`wmi_leitor`), a leitura roda numa thread própria e o coletor de 1 s só lê o último
//! resultado guardado aqui (RN11). O mapeamento dos valores é puro e testado em qualquer sistema.

use super::gpu_uso::{AGUARDANDO_LEITURA, LEITURA_VELHA};
#[cfg_attr(not(windows), allow(unused_imports))]
use super::wmi_leitor::validar;
use super::wmi_leitor::VALIDADE;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

/// Sem `nvml.dll`, sem placa NVIDIA, driver parado ou toda leitura falhando
pub const SEM_NVIDIA: &str = "sem_nvidia";

/// PREMISSA: acima disto o valor do sensor não é temperatura de chip, é leitura quebrada
pub(super) const TEMPERATURA_MAXIMA_C: u32 = 150;
/// PREMISSA: 1 MB = 1 MiB, a mesma conta da VRAM do registro (RN14c)
const BYTES_POR_MB: u64 = 1024 * 1024;

/// O que a NVML entregou; cada campo é independente (o que falhou fica `None`)
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DadosNvml {
    pub nome: Option<String>,
    pub temperatura_c: Option<f32>,
    pub uso_pct: Option<f32>,
    pub vram_usada_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Leitura {
    Dados(DadosNvml),
    Sem { motivo: &'static str, detalhe: Option<String> },
}

#[cfg_attr(not(windows), allow(dead_code))]
static GUARDADA: Mutex<Option<(Instant, Leitura)>> = Mutex::new(None);

#[cfg_attr(not(windows), allow(dead_code))]
fn guardada() -> MutexGuard<'static, Option<(Instant, Leitura)>> {
    GUARDADA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Última leitura da NVML. `None` = não se aplica (fora do Windows). No Windows sempre há resposta:
/// leitura boa, ausente com motivo, ainda aguardando a primeira consulta ou velha demais
pub fn ler() -> Option<Leitura> {
    #[cfg(windows)]
    {
        windows_impl::iniciar();
        Some(resolver(validar(&guardada(), Instant::now())))
    }
    #[cfg(not(windows))]
    None
}

/// Leitura guardada (se houver) → o que a coleta usa: sem nada guardado ainda é "aguardando";
/// passou da validade vira "velha", nunca o último valor como se fosse o atual (RN15)
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn resolver(guardada: Option<Result<Leitura, u64>>) -> Leitura {
    match guardada {
        None => Leitura::Sem { motivo: AGUARDANDO_LEITURA, detalhe: None },
        Some(Err(segundos)) => Leitura::Sem {
            motivo: LEITURA_VELHA,
            detalhe: Some(format!("a última leitura da NVML tem {segundos} s (limite {} s)", VALIDADE.as_secs())),
        },
        Some(Ok(leitura)) => leitura,
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn temperatura_valida(graus: u32) -> Option<f32> {
    (graus <= TEMPERATURA_MAXIMA_C).then_some(graus as f32)
}

#[cfg_attr(not(windows), allow(dead_code))]
fn uso_valido(percentual: u32) -> f32 {
    percentual.min(100) as f32
}

/// (usada, total) em MB a partir de bytes. Total zero ou usada maior que o total é leitura
/// quebrada: as duas ficam ausentes em vez de mostrar um número que não faz sentido
#[cfg_attr(not(windows), allow(dead_code))]
fn vram_em_mb(usada_bytes: u64, total_bytes: u64) -> (Option<u64>, Option<u64>) {
    if total_bytes == 0 || usada_bytes > total_bytes {
        return (None, None);
    }
    (Some(usada_bytes / BYTES_POR_MB), Some(total_bytes / BYTES_POR_MB))
}

/// Resultados crus das quatro chamadas da NVML (erro já em texto) → leitura. Cada campo vale por si;
/// só se as quatro falharem a placa conta como "sem NVIDIA", com os erros juntos no detalhe
#[cfg_attr(not(windows), allow(dead_code))]
fn interpretar(
    nome: Result<String, String>,
    temperatura_graus: Result<u32, String>,
    uso_percentual: Result<u32, String>,
    memoria_bytes: Result<(u64, u64), String>,
) -> Leitura {
    let erros: Vec<&str> = [
        nome.as_ref().err(),
        temperatura_graus.as_ref().err(),
        uso_percentual.as_ref().err(),
        memoria_bytes.as_ref().err(),
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
    .collect();
    if erros.len() == 4 {
        return Leitura::Sem { motivo: SEM_NVIDIA, detalhe: Some(erros.join("; ")) };
    }
    let (vram_usada_mb, vram_total_mb) = memoria_bytes.map_or((None, None), |(u, t)| vram_em_mb(u, t));
    Leitura::Dados(DadosNvml {
        nome: nome.ok().filter(|n| !n.trim().is_empty()),
        temperatura_c: temperatura_graus.ok().and_then(temperatura_valida),
        uso_pct: uso_percentual.ok().map(uso_valido),
        vram_usada_mb,
        vram_total_mb,
    })
}

#[cfg(windows)]
mod windows_impl {
    use super::{guardada, interpretar, Leitura, SEM_NVIDIA};
    use crate::coleta::registro;
    use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
    use nvml_wrapper::Nvml;
    use std::sync::Once;
    use std::time::{Duration, Instant};

    /// PREMISSA: o mesmo intervalo do WMI (2,5 s); a NVML responde em microssegundos, mas a coleta
    /// só precisa de uma leitura nova a cada tick e a validade é de 10 s (RN14f)
    const INTERVALO: Duration = Duration::from_millis(2500);

    /// Sobe a thread uma única vez
    pub fn iniciar() {
        static UMA_VEZ: Once = Once::new();
        UMA_VEZ.call_once(|| {
            if let Err(e) = std::thread::Builder::new().name("leitor-nvml".into()).spawn(laco) {
                let texto = format!("thread do leitor NVML não iniciou: {e}");
                registro::registrar("nvml", &texto);
                *guardada() = Some((Instant::now(), Leitura::Sem { motivo: SEM_NVIDIA, detalhe: Some(texto) }));
            }
        });
    }

    fn laco() {
        let mut nvml: Option<Nvml> = None;
        loop {
            // Pânico numa volta não mata a thread: a NVML é descartada e a próxima volta recomeça
            let volta = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| volta(&mut nvml)));
            if volta.is_err() {
                nvml = None;
                registro::registrar("nvml_thread", "pânico numa volta da leitura NVML; a thread continua");
            }
            std::thread::sleep(INTERVALO);
        }
    }

    fn volta(nvml: &mut Option<Nvml>) {
        let leitura = ler_nvml(nvml);
        match &leitura {
            Leitura::Sem { detalhe: Some(texto), .. } => registro::registrar("nvml", texto),
            _ => registro::limpar("nvml"),
        }
        *guardada() = Some((Instant::now(), leitura));
    }

    /// Abre a NVML se preciso (sem `nvml.dll` ou sem NVIDIA o `init` falha: sem placa) e lê a placa 0.
    /// Leitura toda ruim descarta a NVML para a próxima volta abrir de novo
    fn ler_nvml(nvml: &mut Option<Nvml>) -> Leitura {
        if nvml.is_none() {
            match Nvml::init() {
                Ok(aberta) => *nvml = Some(aberta),
                Err(e) => {
                    return Leitura::Sem { motivo: SEM_NVIDIA, detalhe: Some(format!("NVML init: {e}")) };
                }
            }
        }
        let leitura = match nvml.as_ref() {
            Some(aberta) => consultar(aberta),
            None => Leitura::Sem { motivo: SEM_NVIDIA, detalhe: Some("NVML ausente".to_string()) },
        };
        if matches!(leitura, Leitura::Sem { .. }) {
            *nvml = None;
        }
        leitura
    }

    /// PREMISSA: com mais de uma placa NVIDIA vale a de índice 0
    fn consultar(nvml: &Nvml) -> Leitura {
        let placa = match nvml.device_by_index(0) {
            Ok(placa) => placa,
            Err(e) => return Leitura::Sem { motivo: SEM_NVIDIA, detalhe: Some(format!("NVML device 0: {e}")) },
        };
        interpretar(
            placa.name().map_err(|e| format!("nome: {e}")),
            placa.temperature(TemperatureSensor::Gpu).map_err(|e| format!("temperatura: {e}")),
            placa.utilization_rates().map(|u| u.gpu).map_err(|e| format!("uso: {e}")),
            placa.memory_info().map(|m| (m.used, m.total)).map_err(|e| format!("memória: {e}")),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const MB: u64 = 1024 * 1024;

    fn erro(texto: &str) -> String {
        texto.to_string()
    }

    #[test]
    fn mapeia_os_quatro_campos_da_placa() {
        let l = interpretar(Ok("NVIDIA GeForce RTX 3060".into()), Ok(67), Ok(42), Ok((2048 * MB, 12288 * MB)));
        assert_eq!(
            l,
            Leitura::Dados(DadosNvml {
                nome: Some("NVIDIA GeForce RTX 3060".into()),
                temperatura_c: Some(67.0),
                uso_pct: Some(42.0),
                vram_usada_mb: Some(2048),
                vram_total_mb: Some(12288),
            })
        );
    }

    #[test]
    fn gpu_parada_e_zero_e_nao_ausente() {
        let Leitura::Dados(d) = interpretar(Ok("X".into()), Ok(35), Ok(0), Ok((0, 8192 * MB))) else {
            panic!("esperava dados");
        };
        assert_eq!((d.uso_pct, d.vram_usada_mb), (Some(0.0), Some(0)));
    }

    #[test]
    fn campo_que_falha_fica_ausente_e_os_outros_continuam() {
        let Leitura::Dados(d) = interpretar(Ok("X".into()), Err(erro("sem sensor")), Ok(10), Err(erro("sem memória"))) else {
            panic!("esperava dados");
        };
        assert_eq!((d.temperatura_c, d.vram_usada_mb, d.vram_total_mb), (None, None, None));
        assert_eq!((d.uso_pct, d.nome.as_deref()), (Some(10.0), Some("X")));
    }

    #[test]
    fn valores_fora_do_possivel_nao_viram_leitura() {
        assert_eq!(temperatura_valida(150), Some(150.0));
        assert_eq!(temperatura_valida(151), None);
        assert_eq!(temperatura_valida(u32::MAX), None);
        assert_eq!(uso_valido(250), 100.0);
        assert_eq!(vram_em_mb(1, 0), (None, None));
        assert_eq!(vram_em_mb(9 * MB, 8 * MB), (None, None));
        assert_eq!(vram_em_mb(8 * MB, 8 * MB), (Some(8), Some(8)));
        // abaixo de 1 MB arredonda para baixo, sem inventar
        assert_eq!(vram_em_mb(MB - 1, 2 * MB + 5), (Some(0), Some(2)));
    }

    #[test]
    fn nome_vazio_nao_conta_como_nome() {
        let Leitura::Dados(d) = interpretar(Ok("  ".into()), Ok(50), Ok(1), Ok((1, 2))) else { panic!("esperava dados") };
        assert_eq!(d.nome, None);
    }

    #[test]
    fn todas_as_chamadas_falhando_e_sem_nvidia_com_o_detalhe() {
        let l = interpretar(Err(erro("a")), Err(erro("b")), Err(erro("c")), Err(erro("d")));
        assert_eq!(l, Leitura::Sem { motivo: SEM_NVIDIA, detalhe: Some("a; b; c; d".into()) });
    }

    #[test]
    fn resolver_distingue_aguardando_velha_e_atual() {
        let boa = Leitura::Dados(DadosNvml::default());
        assert_eq!(resolver(Some(Ok(boa.clone()))), boa);
        assert_eq!(resolver(None), Leitura::Sem { motivo: AGUARDANDO_LEITURA, detalhe: None });
        let Leitura::Sem { motivo, detalhe } = resolver(Some(Err(11))) else { panic!("esperava sem leitura") };
        assert_eq!(motivo, LEITURA_VELHA);
        assert!(detalhe.unwrap().contains("11 s"));
    }

    #[test]
    fn cache_vale_10_s_e_depois_vira_velha() {
        let t0 = Instant::now();
        let guardada = Some((t0, Leitura::Dados(DadosNvml { uso_pct: Some(5.0), ..Default::default() })));
        assert!(matches!(resolver(validar(&guardada, t0 + Duration::from_secs(10))), Leitura::Dados(_)));
        assert!(matches!(
            resolver(validar(&guardada, t0 + Duration::from_secs(11))),
            Leitura::Sem { motivo: LEITURA_VELHA, .. }
        ));
    }

    #[test]
    fn fora_do_windows_nao_se_aplica() {
        if cfg!(not(windows)) {
            assert_eq!(ler(), None);
        }
    }
}
