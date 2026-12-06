use serde::{Deserialize, Serialize};
use sysinfo::Components;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaGpu {
    pub uso_pct: Option<f32>,        // 0–100, None se não disponível
    pub temperatura_c: Option<f32>,
    pub vram_usada_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub nome: Option<String>,
}

pub fn coletar(components: &mut Components) -> MetricaGpu {
    // Atualiza só o sensor usado (RN11)
    let temperatura_c = components
        .iter_mut()
        .find(|c| {
            let name = c.label().to_lowercase();
            name.contains("gpu") || name.contains("video") || name.contains("display")
        })
        .map(|c| {
            c.refresh();
            c.temperature()
        });

    // `sysinfo` não expõe uso nem nome: no macOS vêm do IOKit; nos demais, None (Fase 4)
    #[cfg(target_os = "macos")]
    let (uso_pct, nome) = {
        let leitura = super::gpu_macos::ler();
        (leitura.uso_pct, leitura.nome)
    };
    #[cfg(not(target_os = "macos"))]
    let (uso_pct, nome) = (None, None);

    // VRAM fica None: memória unificada não é VRAM, e não há leitura confiável
    MetricaGpu {
        uso_pct,
        temperatura_c,
        vram_usada_mb: None,
        vram_total_mb: None,
        nome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn metrica_gpu_serializa() {
        let m = MetricaGpu {
            uso_pct: Some(58.0),
            temperatura_c: Some(72.0),
            vram_usada_mb: Some(4096),
            vram_total_mb: Some(8192),
            nome: Some("NVIDIA RTX 3060".to_string()),
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("uso_pct"));
        assert!(json.contains("58.0"));
    }

    #[test]
    fn metrica_gpu_sem_dados_serializa() {
        let m = MetricaGpu {
            uso_pct: None,
            temperatura_c: None,
            vram_usada_mb: None,
            vram_total_mb: None,
            nome: None,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("null"));
    }
}
