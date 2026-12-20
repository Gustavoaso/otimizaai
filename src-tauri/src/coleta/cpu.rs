use super::sensor::{self, Sensor};
use serde::{Deserialize, Serialize};
use sysinfo::{Components, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaCpu {
    pub uso_total: f32,             // 0.0–100.0
    pub uso_por_nucleo: Vec<f32>,   // um por núcleo lógico
    pub frequencia_mhz: u64,
    pub temperatura_c: Option<f32>, // None se o SO não expor
    pub temperatura_motivo: Option<String>, // por que está None (ver sensor.rs)
    pub num_nucleos_fisicos: usize,
    pub num_nucleos_logicos: usize,
}

/// O que a coleta de CPU pede ao sistema
pub trait FonteCpu {
    fn atualizar(&mut self);
    fn uso_total(&self) -> f32;
    /// (uso em %, frequência em MHz) de cada núcleo lógico
    fn nucleos(&self) -> Vec<(f32, u64)>;
    fn nucleos_fisicos(&self) -> Option<usize>;
}

impl FonteCpu for System {
    fn atualizar(&mut self) {
        self.refresh_cpu_all();
    }

    fn uso_total(&self) -> f32 {
        self.global_cpu_usage()
    }

    fn nucleos(&self) -> Vec<(f32, u64)> {
        self.cpus().iter().map(|c| (c.cpu_usage(), c.frequency())).collect()
    }

    fn nucleos_fisicos(&self) -> Option<usize> {
        self.physical_core_count()
    }
}

pub fn coletar(sys: &mut System, components: &mut Components) -> MetricaCpu {
    // Busca sensor com nome relacionado à CPU — suporte varia por SO e hardware
    ler(sys, components.iter_mut())
}

fn ler<'a, S: Sensor + 'a>(
    fonte: &mut impl FonteCpu,
    sensores: impl IntoIterator<Item = &'a mut S>,
) -> MetricaCpu {
    fonte.atualizar();
    let nucleos = fonte.nucleos();

    let (temperatura_c, motivo) = sensor::temperatura(sensores, &["cpu", "package", "tdie"], cfg!(windows));
    MetricaCpu {
        uso_total: fonte.uso_total(),
        uso_por_nucleo: nucleos.iter().map(|(uso, _)| *uso).collect(),
        frequencia_mhz: nucleos.first().map(|(_, mhz)| *mhz).unwrap_or(0),
        temperatura_c,
        temperatura_motivo: motivo.map(String::from),
        num_nucleos_fisicos: fonte.nucleos_fisicos().unwrap_or(0),
        num_nucleos_logicos: nucleos.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coleta::sensor::falso::SensorFalso;

    // Só publica os valores depois de atualizada, como o sysinfo
    #[derive(Default)]
    struct CpuFalsa {
        atualizada: bool,
        nucleos: Vec<(f32, u64)>,
        fisicos: Option<usize>,
    }

    impl FonteCpu for CpuFalsa {
        fn atualizar(&mut self) {
            self.atualizada = true;
        }

        fn uso_total(&self) -> f32 {
            if self.atualizada { 42.0 } else { 0.0 }
        }

        fn nucleos(&self) -> Vec<(f32, u64)> {
            if self.atualizada { self.nucleos.clone() } else { vec![] }
        }

        fn nucleos_fisicos(&self) -> Option<usize> {
            self.fisicos
        }
    }

    fn cpu_falsa() -> CpuFalsa {
        CpuFalsa { nucleos: vec![(40.0, 3600), (44.0, 2400)], fisicos: Some(1), ..Default::default() }
    }

    fn temperatura_de(sensores: &mut [SensorFalso]) -> Option<f32> {
        ler(&mut cpu_falsa(), sensores).temperatura_c
    }

    #[test]
    fn converte_a_leitura_do_sistema() {
        let m = ler(&mut cpu_falsa(), &mut [SensorFalso::new("CPU die", 65.0)]);

        assert_eq!(m.uso_total, 42.0);
        assert_eq!(m.uso_por_nucleo, vec![40.0, 44.0]);
        assert_eq!(m.frequencia_mhz, 3600);
        assert_eq!(m.temperatura_c, Some(65.0));
        assert_eq!(m.num_nucleos_fisicos, 1);
        assert_eq!(m.num_nucleos_logicos, 2);
    }

    #[test]
    fn sistema_sem_dados_vira_zero() {
        let m = ler(&mut CpuFalsa::default(), &mut Vec::<SensorFalso>::new());

        assert!(m.uso_por_nucleo.is_empty());
        assert_eq!(m.frequencia_mhz, 0);
        assert_eq!(m.num_nucleos_fisicos, 0);
        assert_eq!(m.num_nucleos_logicos, 0);
        assert_eq!(m.temperatura_c, None);
    }

    #[test]
    fn reconhece_os_nomes_de_sensor_de_cpu_e_le_so_o_escolhido() {
        for rotulo in ["CPU die", "Package id 0", "k10temp Tdie"] {
            let mut sensores = [
                SensorFalso::new("nvme", 30.0),
                SensorFalso::new(rotulo, 71.0),
                SensorFalso::new("cpu 2", 90.0),
            ];

            assert_eq!(temperatura_de(&mut sensores), Some(71.0), "{rotulo}");
            assert_eq!(sensores.map(|s| s.leituras), [0, 1, 0]);
        }
    }

    #[test]
    fn sem_sensor_de_cpu_nao_ha_temperatura() {
        assert_eq!(temperatura_de(&mut [SensorFalso::new("nvme", 30.0)]), None);
    }

    // No Windows o sysinfo só devolve "Computer": sem leitura, mas com motivo para a tela
    #[test]
    fn sensor_computer_do_windows_fica_sem_leitura_com_motivo() {
        let m = ler(&mut cpu_falsa(), &mut [SensorFalso::new("Computer", 40.0)]);

        assert_eq!(m.temperatura_c, None);
        let esperado = if cfg!(windows) { "sem_sensor_no_windows" } else { "sem_sensor" };
        assert_eq!(m.temperatura_motivo.as_deref(), Some(esperado));
        assert_eq!(ler(&mut cpu_falsa(), &mut [SensorFalso::new("CPU die", 65.0)]).temperatura_motivo, None);
    }

    #[test]
    fn falha_de_leitura_do_sensor_nao_vira_temperatura() {
        for valor in [f32::NAN, f32::INFINITY] {
            assert_eq!(temperatura_de(&mut [SensorFalso::new("cpu", valor)]), None);
        }
    }
}
