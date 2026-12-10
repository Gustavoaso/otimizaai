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

/// Temperatura do primeiro sensor cujo nome contém um dos termos. `None` sem sensor ou com
/// leitura que falhou (o sysinfo devolve NaN no Linux). Só o escolhido é relido (RN11)
pub fn temperatura<'a, S: Sensor + 'a>(
    sensores: impl IntoIterator<Item = &'a mut S>,
    termos: &[&str],
) -> Option<f32> {
    sensores
        .into_iter()
        .find(|s| {
            let nome = s.rotulo().to_lowercase();
            termos.iter().any(|termo| nome.contains(termo))
        })
        .map(|s| s.ler())
        .filter(|t| t.is_finite())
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
