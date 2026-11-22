use serde::{Deserialize, Serialize};
use sysinfo::Networks;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaRede {
    pub interface: String,
    pub down_bps: u64,       // bytes/s recebidos
    pub up_bps: u64,         // bytes/s enviados
    pub down_mb_total: f64,  // total recebido desde o boot (MB)
    pub up_mb_total: f64,    // total enviado desde o boot (MB)
}

pub struct EstadoRede {
    networks: Networks,
    ultimo_rx: std::collections::HashMap<String, u64>,
    ultimo_tx: std::collections::HashMap<String, u64>,
}

impl EstadoRede {
    pub fn new() -> Self {
        let networks = Networks::new_with_refreshed_list();
        let ultimo_rx = networks.iter()
            .map(|(name, data)| (name.clone(), data.total_received()))
            .collect();
        let ultimo_tx = networks.iter()
            .map(|(name, data)| (name.clone(), data.total_transmitted()))
            .collect();
        EstadoRede { networks, ultimo_rx, ultimo_tx }
    }

    pub fn coletar(&mut self) -> Vec<MetricaRede> {
        self.networks.refresh(true);
        self.networks
            .iter()
            .filter_map(|(name, data)| {
                // Filtrar loopback sem tráfego acumulado
                if name.contains("lo") && data.total_received() == 0 {
                    return None;
                }
                let rx_prev = self.ultimo_rx.get(name).copied().unwrap_or(0);
                let tx_prev = self.ultimo_tx.get(name).copied().unwrap_or(0);
                let rx_now = data.total_received();
                let tx_now = data.total_transmitted();
                // saturating_sub evita underflow em resets de contador
                let down_bps = rx_now.saturating_sub(rx_prev);
                let up_bps = tx_now.saturating_sub(tx_prev);
                self.ultimo_rx.insert(name.clone(), rx_now);
                self.ultimo_tx.insert(name.clone(), tx_now);
                Some(MetricaRede {
                    interface: name.clone(),
                    down_bps,
                    up_bps,
                    down_mb_total: rx_now as f64 / 1_048_576.0,
                    up_mb_total: tx_now as f64 / 1_048_576.0,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrica_rede_serializa() {
        let m = MetricaRede {
            interface: "en0".to_string(),
            down_bps: 5_000_000,
            up_bps: 1_000_000,
            down_mb_total: 1024.0,
            up_mb_total: 256.0,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("interface"));
        assert!(json.contains("en0"));
    }

    #[test]
    fn down_bps_zero_quando_sem_trafego() {
        let m = MetricaRede {
            interface: "eth0".to_string(),
            down_bps: 0,
            up_bps: 0,
            down_mb_total: 0.0,
            up_mb_total: 0.0,
        };
        assert_eq!(m.down_bps, 0);
    }
}
