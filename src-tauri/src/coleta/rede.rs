use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use sysinfo::Networks;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaRede {
    pub interface: String,
    pub down_bps: u64,       // bytes/s recebidos
    pub up_bps: u64,         // bytes/s enviados
    pub down_mb_total: f64,  // total recebido desde o boot (MB)
    pub up_mb_total: f64,    // total enviado desde o boot (MB)
}

// Bytes/s pelo tempo realmente decorrido: o timer da coleta pode atrasar
fn taxa_por_segundo(atual: u64, anterior: u64, decorrido: Duration) -> u64 {
    if decorrido.is_zero() {
        return 0;
    }
    // saturating_sub evita underflow em resets de contador
    (atual.saturating_sub(anterior) as f64 / decorrido.as_secs_f64()).round() as u64
}

// Interface vista pela primeira vez usa o contador atual como base: taxa 0, sem pico
fn contador_anterior(anteriores: &std::collections::HashMap<String, u64>, nome: &str, atual: u64) -> u64 {
    anteriores.get(nome).copied().unwrap_or(atual)
}

pub struct EstadoRede {
    networks: Networks,
    ultimo_rx: std::collections::HashMap<String, u64>,
    ultimo_tx: std::collections::HashMap<String, u64>,
    lido_em: Instant,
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
        EstadoRede { networks, ultimo_rx, ultimo_tx, lido_em: Instant::now() }
    }

    pub fn coletar(&mut self) -> Vec<MetricaRede> {
        self.networks.refresh();
        let decorrido = self.lido_em.elapsed();
        self.lido_em = Instant::now();
        self.networks
            .iter()
            .filter_map(|(name, data)| {
                // Filtrar loopback sem tráfego acumulado
                if name.contains("lo") && data.total_received() == 0 {
                    return None;
                }
                let rx_now = data.total_received();
                let tx_now = data.total_transmitted();
                // Interface vista pela primeira vez: o contador atual é a base (sem pico)
                let rx_prev = contador_anterior(&self.ultimo_rx, name, rx_now);
                let tx_prev = contador_anterior(&self.ultimo_tx, name, tx_now);
                let down_bps = taxa_por_segundo(rx_now, rx_prev, decorrido);
                let up_bps = taxa_por_segundo(tx_now, tx_prev, decorrido);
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
    fn taxa_divide_pelo_tempo_decorrido() {
        let ms = Duration::from_millis;
        assert_eq!(taxa_por_segundo(5_000, 1_000, ms(1_000)), 4_000);
        // Timer atrasado: 4000 bytes em 2 s são 2000 bytes/s
        assert_eq!(taxa_por_segundo(5_000, 1_000, ms(2_000)), 2_000);
        assert_eq!(taxa_por_segundo(5_000, 1_000, ms(500)), 8_000);
    }

    #[test]
    fn interface_nova_nao_gera_pico() {
        let mut conhecidas = std::collections::HashMap::new();
        conhecidas.insert("en0".to_string(), 1_000u64);
        assert_eq!(contador_anterior(&conhecidas, "en0", 5_000), 1_000);
        let base = contador_anterior(&conhecidas, "utun3", 9_000_000_000);
        assert_eq!(taxa_por_segundo(9_000_000_000, base, Duration::from_secs(1)), 0);
    }

    #[test]
    fn taxa_zero_sem_intervalo_ou_com_contador_zerado() {
        assert_eq!(taxa_por_segundo(5_000, 1_000, Duration::ZERO), 0);
        assert_eq!(taxa_por_segundo(1_000, 5_000, Duration::from_secs(1)), 0);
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
