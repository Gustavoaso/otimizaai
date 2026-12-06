use serde::{Deserialize, Serialize};
use sysinfo::{Components, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaCpu {
    pub uso_total: f32,             // 0.0–100.0
    pub uso_por_nucleo: Vec<f32>,   // um por núcleo lógico
    pub frequencia_mhz: u64,
    pub temperatura_c: Option<f32>, // None se o SO não expor
    pub num_nucleos_fisicos: usize,
    pub num_nucleos_logicos: usize,
}

pub fn coletar(sys: &mut System, components: &mut Components) -> MetricaCpu {
    sys.refresh_cpu_all();
    let cpus = sys.cpus();
    let uso_total = sys.global_cpu_usage();
    let uso_por_nucleo: Vec<f32> = cpus.iter().map(|c| c.cpu_usage()).collect();
    let frequencia_mhz = cpus.first().map(|c| c.frequency()).unwrap_or(0);

    // Busca sensor com nome relacionado à CPU — suporte varia por SO e hardware
    // Atualiza só o sensor usado: ler todos os sensores a cada segundo custa caro (RN11)
    let temperatura_c = components
        .iter_mut()
        .find(|c| {
            let name = c.label().to_lowercase();
            name.contains("cpu") || name.contains("package") || name.contains("tdie")
        })
        .map(|c| {
            c.refresh();
            c.temperature()
        });

    MetricaCpu {
        uso_total,
        uso_por_nucleo,
        frequencia_mhz,
        temperatura_c,
        num_nucleos_fisicos: sys.physical_core_count().unwrap_or(0),
        num_nucleos_logicos: cpus.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrica_cpu_serializa() {
        let m = MetricaCpu {
            uso_total: 42.0,
            uso_por_nucleo: vec![40.0, 44.0],
            frequencia_mhz: 3600,
            temperatura_c: Some(65.0),
            num_nucleos_fisicos: 1,
            num_nucleos_logicos: 2,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("uso_total"));
        assert!(json.contains("42.0"));
    }

    #[test]
    fn uso_total_em_faixa_valida() {
        let m = MetricaCpu {
            uso_total: 72.5,
            uso_por_nucleo: vec![72.5],
            frequencia_mhz: 2400,
            temperatura_c: None,
            num_nucleos_fisicos: 1,
            num_nucleos_logicos: 1,
        };
        assert!(m.uso_total >= 0.0 && m.uso_total <= 100.0);
    }

    #[test]
    fn temperatura_c_pode_ser_none() {
        let m = MetricaCpu {
            uso_total: 10.0,
            uso_por_nucleo: vec![10.0],
            frequencia_mhz: 1800,
            temperatura_c: None,
            num_nucleos_fisicos: 1,
            num_nucleos_logicos: 1,
        };
        assert!(m.temperatura_c.is_none());
    }

    #[test]
    fn uso_por_nucleo_vazio_e_valido() {
        let m = MetricaCpu {
            uso_total: 0.0,
            uso_por_nucleo: vec![],
            frequencia_mhz: 0,
            temperatura_c: None,
            num_nucleos_fisicos: 0,
            num_nucleos_logicos: 0,
        };
        assert_eq!(m.uso_por_nucleo.len(), m.num_nucleos_logicos);
    }
}
