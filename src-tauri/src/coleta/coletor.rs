//! Único leitor dos sensores. Uso de CPU e banda são calculados pela diferença desde a
//! leitura anterior: com dois leitores, um encurtaria a janela do outro (e custaria em dobro).

use super::cpu::{self, MetricaCpu};
use super::disco::{EstadoDisco, MetricaDisco};
use super::gpu::{self, MetricaGpu};
use super::ram::{self, MetricaRam};
use super::rede::{EstadoRede, MetricaRede};
use sysinfo::{Components, System};

#[derive(Debug, Clone)]
pub struct Leituras {
    pub cpu: MetricaCpu,
    pub gpu: MetricaGpu,
    pub ram: MetricaRam,
    pub discos: Vec<MetricaDisco>,
    pub redes: Vec<MetricaRede>,
}

pub struct Coletor {
    sys: System,
    components: Components,
    rede: EstadoRede,
    disco: EstadoDisco,
    ultima: Option<Leituras>,
}

impl Coletor {
    pub fn new() -> Self {
        Coletor {
            sys: System::new_all(),
            components: Components::new_with_refreshed_list(),
            rede: EstadoRede::new(),
            disco: EstadoDisco::default(),
            ultima: None,
        }
    }

    /// Lê o hardware agora. Quem chama no ritmo de 1 s é a tarefa periódica.
    pub fn amostrar(&mut self) -> &Leituras {
        let leituras = self.ler();
        self.ultima.insert(leituras)
    }

    /// Última amostra, sem reler; só lê se a tarefa ainda não fez a primeira.
    pub fn atual(&mut self) -> &Leituras {
        let leituras = match self.ultima.take() {
            Some(leituras) => leituras,
            None => self.ler(),
        };
        self.ultima.insert(leituras)
    }

    fn ler(&mut self) -> Leituras {
        Leituras {
            cpu: cpu::coletar(&mut self.sys, &mut self.components),
            gpu: gpu::coletar(&mut self.components),
            ram: ram::coletar(&mut self.sys),
            discos: self.disco.coletar(),
            redes: self.rede.coletar(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atual_reaproveita_a_amostra_sem_reler() {
        let mut coletor = Coletor::new();
        coletor.amostrar();
        // Marca impossível: se `atual` relesse o hardware, ela sumiria
        if let Some(leituras) = coletor.ultima.as_mut() {
            leituras.ram.total_mb = u64::MAX;
        }

        assert_eq!(coletor.atual().ram.total_mb, u64::MAX);
        assert_ne!(coletor.amostrar().ram.total_mb, u64::MAX);
    }

    #[test]
    fn atual_le_quando_ainda_nao_ha_amostra() {
        assert!(Coletor::new().atual().ram.total_mb > 0);
    }
}
