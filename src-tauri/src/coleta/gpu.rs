use super::gpu_uso;
use super::sensor::{self, Sensor};
use serde::{Deserialize, Serialize};
use sysinfo::Components;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaGpu {
    pub uso_pct: Option<f32>,        // 0–100, None se não disponível
    pub uso_motivo: Option<String>,  // por que o uso está None (ver gpu_uso.rs)
    pub uso_detalhe_tecnico: Option<String>, // erro técnico do sistema, para a tela e o suporte
    pub temperatura_c: Option<f32>,
    pub temperatura_motivo: Option<String>, // por que a temperatura está None (ver sensor.rs)
    pub vram_usada_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub nome: Option<String>,
}

pub fn coletar(components: &mut Components) -> MetricaGpu {
    // `sysinfo` não expõe uso nem nome: no macOS vêm do IOKit; no Windows, o uso vem do contador
    // GPUEngine (WMI, com cache); no Linux, nada
    #[cfg(target_os = "macos")]
    let (uso_pct, nome, uso_motivo, uso_detalhe) = {
        let leitura = super::gpu_macos::ler();
        (leitura.uso_pct, leitura.nome, None, None)
    };
    #[cfg(not(target_os = "macos"))]
    let (uso_pct, nome, uso_motivo, uso_detalhe) = {
        let leitura = gpu_uso::ler();
        (leitura.uso_pct, None, leitura.motivo, leitura.detalhe)
    };

    let mut metrica = montar(components.iter_mut(), uso_pct, nome, uso_motivo);
    metrica.uso_detalhe_tecnico = uso_detalhe;
    metrica
}

/// Junta a leitura do sistema (uso e nome) com a do sensor de temperatura
fn montar<'a, S: Sensor + 'a>(
    sensores: impl IntoIterator<Item = &'a mut S>,
    uso_pct: Option<f32>,
    nome: Option<String>,
    uso_motivo: Option<&'static str>,
) -> MetricaGpu {
    let (temperatura_c, motivo) = sensor::temperatura(sensores, &["gpu", "video", "display"], cfg!(windows));
    // VRAM fica None: memória unificada não é VRAM, e não há leitura confiável
    MetricaGpu {
        uso_pct,
        uso_motivo: uso_motivo.map(String::from),
        uso_detalhe_tecnico: None,
        temperatura_c,
        temperatura_motivo: motivo.map(String::from),
        vram_usada_mb: None,
        vram_total_mb: None,
        nome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coleta::sensor::falso::SensorFalso;

    // Todo Mac Apple Silicon publica o IOAccelerator: aqui a ausência é defeito
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn coletar_le_uso_e_nome_reais_no_apple_silicon() {
        let m = coletar(&mut Components::new());

        let uso = m.uso_pct.expect("uso da GPU não lido");
        assert!((0.0..=100.0).contains(&uso), "uso fora da faixa: {uso}");
        assert!(m.nome.expect("nome da GPU não lido").starts_with("Apple"));
        // Memória unificada não é VRAM
        assert_eq!(m.vram_usada_mb, None);
        assert_eq!(m.vram_total_mb, None);
    }

    fn temperatura_de(sensores: &mut [SensorFalso]) -> Option<f32> {
        montar(sensores, None, None, None).temperatura_c
    }

    #[test]
    fn monta_a_metrica_com_a_leitura_e_o_sensor() {
        let m = montar(&mut [SensorFalso::new("GPU die", 72.0)], Some(58.0), Some("GPU Exemplo".into()), None);

        assert_eq!(m.uso_pct, Some(58.0));
        assert_eq!(m.nome.as_deref(), Some("GPU Exemplo"));
        assert_eq!(m.temperatura_c, Some(72.0));
        assert_eq!((m.vram_usada_mb, m.vram_total_mb), (None, None));
    }

    #[test]
    fn reconhece_os_nomes_de_sensor_de_gpu() {
        for rotulo in ["amdgpu edge", "Video", "Display"] {
            let mut sensores = [SensorFalso::new("cpu", 50.0), SensorFalso::new(rotulo, 61.0)];

            assert_eq!(temperatura_de(&mut sensores), Some(61.0), "{rotulo}");
            assert_eq!(sensores.map(|s| s.leituras), [0, 1]);
        }
    }

    #[test]
    fn sem_sensor_ou_sem_leitura_do_sistema_tudo_fica_ausente() {
        let m = montar(&mut [SensorFalso::new("cpu", 50.0)], None, None, Some("sem_dados"));

        assert_eq!((m.uso_pct, m.nome, m.temperatura_c), (None, None, None));
        // O motivo de cada leitura ausente segue junto, para a tela explicar
        assert_eq!(m.uso_motivo.as_deref(), Some("sem_dados"));
        let esperado = if cfg!(windows) { "sem_sensor_no_windows" } else { "sem_sensor" };
        assert_eq!(m.temperatura_motivo.as_deref(), Some(esperado));
    }

    // Rótulo real do sysinfo no Windows: "Computer" não casa com nenhum termo de GPU
    #[test]
    fn sensor_computer_do_windows_nao_vira_temperatura_da_gpu() {
        let m = montar(&mut [SensorFalso::new("Computer", 45.0)], None, None, None);

        assert_eq!(m.temperatura_c, None);
        assert!(m.temperatura_motivo.is_some());
    }

    #[test]
    fn falha_de_leitura_do_sensor_nao_vira_temperatura() {
        assert_eq!(temperatura_de(&mut [SensorFalso::new("gpu", f32::NAN)]), None);
    }
}
