use serde::{Deserialize, Serialize};
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaRam {
    pub usada_mb: u64,
    pub total_mb: u64,
    pub uso_pct: f32,          // 0–100
    pub swap_usada_mb: u64,
    pub swap_total_mb: u64,
    pub swap_uso_pct: f32,     // 0–100; 0 se swap_total == 0
}

pub fn coletar(sys: &mut System) -> MetricaRam {
    sys.refresh_memory();

    let usada = sys.used_memory() / 1024 / 1024;
    let total = sys.total_memory() / 1024 / 1024;
    let uso_pct = if total > 0 {
        (usada as f32 / total as f32) * 100.0
    } else {
        0.0
    };

    let swap_usada = sys.used_swap() / 1024 / 1024;
    let swap_total = sys.total_swap() / 1024 / 1024;
    let swap_uso_pct = if swap_total > 0 {
        (swap_usada as f32 / swap_total as f32) * 100.0
    } else {
        0.0
    };

    MetricaRam {
        usada_mb: usada,
        total_mb: total,
        uso_pct,
        swap_usada_mb: swap_usada,
        swap_total_mb: swap_total,
        swap_uso_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrica_ram_serializa() {
        let m = MetricaRam {
            usada_mb: 8192,
            total_mb: 16384,
            uso_pct: 50.0,
            swap_usada_mb: 512,
            swap_total_mb: 2048,
            swap_uso_pct: 25.0,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("usada_mb"));
        assert!(json.contains("8192"));
    }

    #[test]
    fn uso_pct_sem_swap() {
        let m = MetricaRam {
            usada_mb: 4096,
            total_mb: 16384,
            uso_pct: 25.0,
            swap_usada_mb: 0,
            swap_total_mb: 0,
            swap_uso_pct: 0.0,
        };
        assert_eq!(m.swap_uso_pct, 0.0);
        assert!(m.uso_pct >= 0.0 && m.uso_pct <= 100.0);
    }
}
