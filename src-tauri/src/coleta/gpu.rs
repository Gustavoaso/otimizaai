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
    components.refresh(true);

    let temperatura_c = components
        .iter()
        .find(|c| {
            let name = c.label().to_lowercase();
            name.contains("gpu") || name.contains("video") || name.contains("display")
        })
        .map(|c| c.temperature());

    // sysinfo não expõe uso de GPU nem VRAM diretamente —
    // PREMISSA: uso_pct e vram ficam None até integração com nvml/Metal (Fase 4)
    MetricaGpu {
        uso_pct: None,
        temperatura_c,
        vram_usada_mb: None,
        vram_total_mb: None,
        nome: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
