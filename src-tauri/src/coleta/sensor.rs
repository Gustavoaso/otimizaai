//! Sensor de temperatura atrás de um trait, para a leitura ser testada sem hardware.

use sysinfo::Component;

pub trait Sensor {
    fn rotulo(&self) -> &str;
    /// Relê o sensor e devolve o valor cru, em °C
    fn ler(&mut self) -> f32;
}

impl Sensor for Component {
    fn rotulo(&self) -> &str {
        self.label()
    }

    fn ler(&mut self) -> f32 {
        self.refresh();
        self.temperature()
    }
}

/// Motivos que a UI traduz em texto (`src/hooks/motivos.ts`)
pub const SEM_SENSOR_NO_WINDOWS: &str = "sem_sensor_no_windows";
pub const SEM_SENSOR: &str = "sem_sensor";
pub const LEITURA_INVALIDA: &str = "leitura_invalida";

/// Temperatura do primeiro sensor cujo nome contém um dos termos, com o motivo quando não há.
/// Sem sensor: no Windows o sysinfo devolve só um sensor chamado "Computer", que nenhum termo
/// casa, então o motivo é próprio dele. Leitura que falhou (NaN no Linux) tem outro motivo.
/// Só o escolhido é relido (RN11)
pub fn temperatura<'a, S: Sensor + 'a>(
    sensores: impl IntoIterator<Item = &'a mut S>,
    termos: &[&str],
    windows: bool,
) -> (Option<f32>, Option<&'static str>) {
    let escolhido = sensores.into_iter().find(|s| {
        let nome = s.rotulo().to_lowercase();
        termos.iter().any(|termo| nome.contains(termo))
    });
    match escolhido {
        None => (None, Some(if windows { SEM_SENSOR_NO_WINDOWS } else { SEM_SENSOR })),
        Some(s) => {
            let t = s.ler();
            if t.is_finite() { (Some(t), None) } else { (None, Some(LEITURA_INVALIDA)) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use falso::SensorFalso;

    // Rótulo real que o sysinfo 0.32 devolve no Windows (windows/component.rs)
    #[test]
    fn windows_so_tem_o_sensor_computer_e_o_motivo_diz_isso() {
        let mut sensores = [SensorFalso::new("Computer", 40.0)];

        let (valor, motivo) = temperatura(&mut sensores, &["cpu", "package", "tdie"], true);

        assert_eq!((valor, motivo), (None, Some(SEM_SENSOR_NO_WINDOWS)));
        assert_eq!(sensores[0].leituras, 0);
    }

    #[test]
    fn fora_do_windows_sem_sensor_tem_motivo_generico() {
        let (valor, motivo) = temperatura(&mut [SensorFalso::new("nvme", 30.0)], &["cpu"], false);

        assert_eq!((valor, motivo), (None, Some(SEM_SENSOR)));
    }

    #[test]
    fn leitura_valida_nao_tem_motivo_e_nan_tem() {
        assert_eq!(temperatura(&mut [SensorFalso::new("cpu", 55.0)], &["cpu"], true), (Some(55.0), None));
        assert_eq!(
            temperatura(&mut [SensorFalso::new("cpu", f32::NAN)], &["cpu"], true),
            (None, Some(LEITURA_INVALIDA))
        );
    }
}

#[cfg(test)]
pub mod falso {
    use super::Sensor;

    pub struct SensorFalso {
        pub rotulo: &'static str,
        pub valor: f32,
        pub leituras: u32,
    }

    impl SensorFalso {
        pub fn new(rotulo: &'static str, valor: f32) -> Self {
            SensorFalso { rotulo, valor, leituras: 0 }
        }
    }

    impl Sensor for SensorFalso {
        fn rotulo(&self) -> &str {
            self.rotulo
        }

        fn ler(&mut self) -> f32 {
            self.leituras += 1;
            self.valor
        }
    }
}
