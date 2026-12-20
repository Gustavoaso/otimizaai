//! Uso da GPU no Windows pelo contador `GPUEngine` (o mesmo do Gerenciador de Tarefas), via WMI.
//! A agregação das linhas é pura e testada em qualquer sistema; só `ler_sistema` toca o Windows.

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const CONTADOR_INDISPONIVEL: &str = "contador_indisponivel";
pub const SEM_DADOS: &str = "sem_dados";
pub const SEM_LEITURA_NO_SISTEMA: &str = "sem_leitura_neste_sistema";

/// PREMISSA: a consulta WMI custa mais que a coleta de 1 s (RN11); 2,5 s com cache é o limite provisório
const INTERVALO_CONSULTA: Duration = Duration::from_millis(2500);

/// Uma linha do contador: `Name` (ex. "pid_4321_luid_0x00000000_0x0000A1B2_phys_0_eng_3_engtype_3D")
/// e `UtilizationPercentage`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaEngine {
    pub nome: String,
    pub utilizacao: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeituraUso {
    pub uso_pct: Option<f32>,
    pub motivo: Option<&'static str>,
}

/// (adaptador, tipo do engine) a partir do `Name`; `None` se o nome não tem o formato esperado
fn separar_nome(nome: &str) -> Option<(&str, &str)> {
    let inicio = nome.find("luid_")?;
    let fim = nome.find("_eng_")?;
    let tipo = &nome[nome.find("engtype_")? + "engtype_".len()..];
    (fim > inicio && !tipo.is_empty()).then(|| (&nome[inicio..fim], tipo))
}

/// Como o Gerenciador de Tarefas: soma os processos por adaptador e tipo de engine (3D, Copy,
/// VideoDecode...) e vale o tipo mais ocupado. Com mais de um adaptador vale o mais ocupado
/// (PREMISSA: o app mostra uma GPU só e o contador não diz qual é a principal). Limitado a 100
pub fn agregar(linhas: &[LinhaEngine]) -> Option<f32> {
    let mut somas: HashMap<(&str, &str), u64> = HashMap::new();
    for l in linhas {
        if let Some(chave) = separar_nome(&l.nome) {
            *somas.entry(chave).or_default() += l.utilizacao;
        }
    }
    somas.into_values().max().map(|m| m.min(100) as f32)
}

pub fn interpretar(lida: Result<Vec<LinhaEngine>, String>) -> LeituraUso {
    match lida {
        Err(_) => LeituraUso { uso_pct: None, motivo: Some(CONTADOR_INDISPONIVEL) },
        Ok(linhas) => match agregar(&linhas) {
            Some(uso) => LeituraUso { uso_pct: Some(uso), motivo: None },
            None => LeituraUso { uso_pct: None, motivo: Some(SEM_DADOS) },
        },
    }
}

#[cfg(windows)]
fn ler_sistema() -> LeituraUso {
    use serde::Deserialize;
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Engine {
        name: Option<String>,
        utilization_percentage: Option<u64>,
    }
    let lida: Result<Vec<Engine>, String> = wmi::WMIConnection::new()
        .and_then(|con| {
            con.raw_query(
                "SELECT Name, UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine",
            )
        })
        .map_err(|e| e.to_string());
    interpretar(lida.map(|v| {
        v.into_iter()
            .filter_map(|e| Some(LinhaEngine { nome: e.name?, utilizacao: e.utilization_percentage.unwrap_or(0) }))
            .collect()
    }))
}

#[cfg(not(windows))]
fn ler_sistema() -> LeituraUso {
    LeituraUso { uso_pct: None, motivo: Some(SEM_LEITURA_NO_SISTEMA) }
}

/// Guarda a última leitura para consultar o sistema só a cada `INTERVALO_CONSULTA`
#[derive(Default)]
pub struct LeitorUso {
    ultima: Option<(Instant, LeituraUso)>,
}

impl LeitorUso {
    pub fn ler(&mut self) -> LeituraUso {
        self.ler_em(Instant::now(), ler_sistema)
    }

    fn ler_em(&mut self, agora: Instant, consultar: impl FnOnce() -> LeituraUso) -> LeituraUso {
        if let Some((quando, leitura)) = self.ultima {
            if agora.saturating_duration_since(quando) < INTERVALO_CONSULTA {
                return leitura;
            }
        }
        let leitura = consultar();
        self.ultima = Some((agora, leitura));
        leitura
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linha(nome: &str, utilizacao: u64) -> LinhaEngine {
        LinhaEngine { nome: nome.into(), utilizacao }
    }

    const A: &str = "luid_0x00000000_0x0000A1B2_phys_0";
    const B: &str = "luid_0x00000000_0x0000C3D4_phys_0";

    fn nome(pid: u32, adaptador: &str, eng: u32, tipo: &str) -> String {
        format!("pid_{pid}_{adaptador}_eng_{eng}_engtype_{tipo}")
    }

    #[test]
    fn soma_os_processos_e_vale_o_tipo_de_engine_mais_ocupado() {
        let linhas = [
            linha(&nome(100, A, 0, "3D"), 30),
            linha(&nome(200, A, 0, "3D"), 25),
            linha(&nome(200, A, 5, "Copy"), 10),
            linha(&nome(300, A, 3, "VideoDecode"), 40),
        ];
        // 3D = 55 vence VideoDecode = 40 e Copy = 10; os tipos não se somam entre si
        assert_eq!(agregar(&linhas), Some(55.0));
    }

    #[test]
    fn engines_do_mesmo_tipo_somam_mesmo_com_numeros_de_engine_diferentes() {
        let linhas = [linha(&nome(1, A, 0, "3D"), 20), linha(&nome(1, A, 1, "3D"), 15)];
        assert_eq!(agregar(&linhas), Some(35.0));
    }

    #[test]
    fn adaptadores_nao_se_misturam_e_vale_o_mais_ocupado() {
        let linhas = [
            linha(&nome(1, A, 0, "3D"), 10),
            linha(&nome(2, B, 0, "3D"), 10),
            linha(&nome(3, B, 0, "3D"), 12),
        ];
        // A = 10, B = 22: somar tudo daria 32 e esconderia que são placas diferentes
        assert_eq!(agregar(&linhas), Some(22.0));
    }

    #[test]
    fn limita_a_100_e_ignora_nome_fora_do_formato() {
        let linhas = [linha(&nome(1, A, 0, "3D"), 80), linha(&nome(2, A, 0, "3D"), 70)];
        assert_eq!(agregar(&linhas), Some(100.0));
        assert_eq!(agregar(&[linha("_Total", 50), linha("pid_1_luid_x_phys_0", 9), linha("", 3)]), None);
        assert_eq!(agregar(&[]), None);
    }

    #[test]
    fn gpu_parada_e_zero_e_nao_ausente() {
        assert_eq!(agregar(&[linha(&nome(1, A, 0, "3D"), 0)]), Some(0.0));
    }

    #[test]
    fn interpretar_da_o_motivo_quando_nao_ha_leitura() {
        assert_eq!(interpretar(Err("sem acesso".into())).motivo, Some(CONTADOR_INDISPONIVEL));
        assert_eq!(interpretar(Ok(vec![])).motivo, Some(SEM_DADOS));
        let boa = interpretar(Ok(vec![linha(&nome(1, A, 0, "3D"), 12)]));
        assert_eq!((boa.uso_pct, boa.motivo), (Some(12.0), None));
    }

    #[test]
    fn consulta_o_sistema_so_depois_do_intervalo() {
        let inicio = Instant::now();
        let mut leitor = LeitorUso::default();
        let mut consultas = 0;
        let mut ler = |leitor: &mut LeitorUso, depois_ms: u64| {
            leitor.ler_em(inicio + Duration::from_millis(depois_ms), || {
                consultas += 1;
                LeituraUso { uso_pct: Some(consultas as f32), motivo: None }
            })
        };

        assert_eq!(ler(&mut leitor, 0).uso_pct, Some(1.0));
        assert_eq!(ler(&mut leitor, 1000).uso_pct, Some(1.0));
        assert_eq!(ler(&mut leitor, 2000).uso_pct, Some(1.0));
        assert_eq!(ler(&mut leitor, 2500).uso_pct, Some(2.0));
        assert_eq!(ler(&mut leitor, 3500).uso_pct, Some(2.0));
    }
}
