//! Único leitor dos sensores. Uso de CPU e banda são calculados pela diferença desde a
//! leitura anterior: com dois leitores, um encurtaria a janela do outro (e custaria em dobro).

use super::cpu::{self, MetricaCpu};
use super::disco::{EstadoDisco, MetricaDisco};
use super::gpu::{self, MetricaGpu};
use super::gpu_uso::LeitorUso;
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
    uso_gpu: LeitorUso,
}

impl Coletor {
    pub fn new() -> Self {
        Coletor {
            sys: System::new_all(),
            components: Components::new_with_refreshed_list(),
            rede: EstadoRede::new(),
            disco: EstadoDisco::default(),
            uso_gpu: LeitorUso::default(),
        }
    }

    /// Lê o hardware agora
    pub fn ler(&mut self) -> Leituras {
        Leituras {
            cpu: cpu::coletar(&mut self.sys, &mut self.components),
            gpu: gpu::coletar(&mut self.components, &mut self.uso_gpu),
            ram: ram::coletar(&mut self.sys),
            discos: self.disco.coletar(),
            redes: self.rede.coletar(),
        }
    }
}
