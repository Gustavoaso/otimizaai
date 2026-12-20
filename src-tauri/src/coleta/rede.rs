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

// Nome exato no Linux, macOS e Windows: "lo" dentro do nome não basta (wlo1, Local Area Connection).
// O IP não serve de critério: o lo0 do macOS também tem endereço fe80:: (link-local)
fn eh_loopback(nome: &str) -> bool {
    matches!(nome, "lo" | "lo0" | "Loopback Pseudo-Interface 1")
}

/// Adaptadores que o Windows lista mas que não são a conexão do usuário (filtros de driver, VM,
/// VPN, Bluetooth). Ex. real: "Ethernet-ExitLag NDIS LightWeight Filter-0000". Espelha `ehVirtual`
/// em `src/hooks/redePrincipal.ts`
fn nome_e_virtual(nome: &str) -> bool {
    const TERMOS: &[&str] = &[
        "lightweight filter", "virtual", "vethernet", "vpn", "vmware", "virtualbox", "npcap",
        "bluetooth", "loopback", "teredo", "isatap", "wan miniport",
    ];
    let n = nome.to_lowercase();
    TERMOS.iter().any(|t| n.contains(t))
}

/// Interface principal: a de maior tráfego entre as físicas; empate (rede parada) vai para a de
/// maior total acumulado; no empate total, a primeira. Se todas parecem virtuais, não filtra
pub fn principal(redes: &[MetricaRede]) -> Option<&MetricaRede> {
    let fisicas: Vec<&MetricaRede> = redes.iter().filter(|r| !nome_e_virtual(&r.interface)).collect();
    let candidatas: Vec<&MetricaRede> = if fisicas.is_empty() { redes.iter().collect() } else { fisicas };
    let trafego = |r: &MetricaRede| r.down_bps.saturating_add(r.up_bps);
    let acumulado = |r: &MetricaRede| r.down_mb_total + r.up_mb_total;
    candidatas.into_iter().reduce(|melhor, r| {
        let maior = match trafego(r).cmp(&trafego(melhor)) {
            std::cmp::Ordering::Equal => acumulado(r) > acumulado(melhor),
            ordem => ordem.is_gt(),
        };
        if maior { r } else { melhor }
    })
}

/// O que a coleta de rede pede ao sistema
pub trait FonteRede {
    fn atualizar(&mut self);
    /// (nome, bytes recebidos, bytes enviados) acumulados por interface
    fn contadores(&self) -> Vec<(String, u64, u64)>;
}

impl FonteRede for Networks {
    fn atualizar(&mut self) {
        // refresh() só atualiza os contadores de quem já está na lista
        self.refresh_list();
    }

    fn contadores(&self) -> Vec<(String, u64, u64)> {
        self.iter()
            .map(|(nome, dados)| (nome.clone(), dados.total_received(), dados.total_transmitted()))
            .collect()
    }
}

pub struct EstadoRede<F: FonteRede = Networks> {
    fonte: F,
    ultimo_rx: std::collections::HashMap<String, u64>,
    ultimo_tx: std::collections::HashMap<String, u64>,
    lido_em: Instant,
}

impl EstadoRede {
    pub fn new() -> Self {
        Self::com_fonte(Networks::new_with_refreshed_list(), Instant::now())
    }
}

impl<F: FonteRede> EstadoRede<F> {
    fn com_fonte(fonte: F, agora: Instant) -> Self {
        let contadores = fonte.contadores();
        let ultimo_rx = contadores.iter().map(|(nome, rx, _)| (nome.clone(), *rx)).collect();
        let ultimo_tx = contadores.iter().map(|(nome, _, tx)| (nome.clone(), *tx)).collect();
        EstadoRede { fonte, ultimo_rx, ultimo_tx, lido_em: agora }
    }

    pub fn coletar(&mut self) -> Vec<MetricaRede> {
        self.coletar_em(Instant::now())
    }

    fn coletar_em(&mut self, agora: Instant) -> Vec<MetricaRede> {
        self.fonte.atualizar();
        let decorrido = agora.saturating_duration_since(self.lido_em);
        self.lido_em = agora;
        // As bases só guardam quem está presente: interface que some e volta recomeça em zero
        let anteriores_rx = std::mem::take(&mut self.ultimo_rx);
        let anteriores_tx = std::mem::take(&mut self.ultimo_tx);
        self.fonte
            .contadores()
            .into_iter()
            .filter_map(|(name, rx_now, tx_now)| {
                // Filtrar loopback sem tráfego acumulado
                if eh_loopback(&name) && rx_now == 0 {
                    return None;
                }
                // Interface vista pela primeira vez: o contador atual é a base (sem pico)
                let rx_prev = contador_anterior(&anteriores_rx, &name, rx_now);
                let tx_prev = contador_anterior(&anteriores_tx, &name, tx_now);
                let down_bps = taxa_por_segundo(rx_now, rx_prev, decorrido);
                let up_bps = taxa_por_segundo(tx_now, tx_prev, decorrido);
                self.ultimo_rx.insert(name.clone(), rx_now);
                self.ultimo_tx.insert(name.clone(), tx_now);
                Some(MetricaRede {
                    interface: name,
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

    // Cada atualização publica o próximo quadro de contadores; sem mais quadros, repete o último
    struct RedeFalsa {
        atual: Vec<(&'static str, u64, u64)>,
        proximos: std::collections::VecDeque<Vec<(&'static str, u64, u64)>>,
    }

    impl FonteRede for RedeFalsa {
        fn atualizar(&mut self) {
            if let Some(quadro) = self.proximos.pop_front() {
                self.atual = quadro;
            }
        }

        fn contadores(&self) -> Vec<(String, u64, u64)> {
            self.atual.iter().map(|&(nome, rx, tx)| (nome.to_string(), rx, tx)).collect()
        }
    }

    type Quadro = Vec<(&'static str, u64, u64)>;

    fn estado(inicial: Quadro, proximos: Vec<Quadro>, agora: Instant) -> EstadoRede<RedeFalsa> {
        EstadoRede::com_fonte(RedeFalsa { atual: inicial, proximos: proximos.into() }, agora)
    }

    fn taxas(metricas: &[MetricaRede]) -> Vec<(&str, u64, u64)> {
        metricas.iter().map(|m| (m.interface.as_str(), m.down_bps, m.up_bps)).collect()
    }

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn converte_contadores_em_taxa_e_total() {
        let inicio = Instant::now();
        let mut rede = estado(
            vec![("en0", 1_048_576, 2_097_152)],
            vec![vec![("en0", 3_145_728, 3_145_728)]],
            inicio,
        );

        let lidas = rede.coletar_em(inicio + 2 * S);

        assert_eq!(taxas(&lidas), [("en0", 1_048_576, 524_288)]);
        assert_eq!(lidas[0].down_mb_total, 3.0);
        assert_eq!(lidas[0].up_mb_total, 3.0);
    }

    #[test]
    fn a_base_de_cada_taxa_e_a_leitura_anterior() {
        let inicio = Instant::now();
        let mut rede = estado(
            vec![("en0", 100, 100)],
            vec![vec![("en0", 600, 200)], vec![("en0", 900, 250)]],
            inicio,
        );

        assert_eq!(taxas(&rede.coletar_em(inicio + S)), [("en0", 500, 100)]);
        assert_eq!(taxas(&rede.coletar_em(inicio + 2 * S)), [("en0", 300, 50)]);
    }

    #[test]
    fn interface_que_aparece_depois_comeca_em_zero() {
        let inicio = Instant::now();
        let mut rede = estado(vec![], vec![vec![("utun3", 9_000, 9_000)]], inicio);

        assert_eq!(taxas(&rede.coletar_em(inicio + S)), [("utun3", 0, 0)]);
    }

    #[test]
    fn contador_zerado_nao_gera_taxa_e_vira_a_nova_base() {
        let inicio = Instant::now();
        let mut rede = estado(
            vec![("en0", 5_000, 5_000)],
            vec![vec![("en0", 100, 100)], vec![("en0", 400, 200)]],
            inicio,
        );

        assert_eq!(taxas(&rede.coletar_em(inicio + S)), [("en0", 0, 0)]);
        assert_eq!(taxas(&rede.coletar_em(inicio + 2 * S)), [("en0", 300, 100)]);
    }

    #[test]
    fn omite_loopback_sem_trafego() {
        let inicio = Instant::now();
        let mut rede = estado(vec![("lo0", 0, 0), ("en0", 0, 0)], vec![], inicio);

        assert_eq!(taxas(&rede.coletar_em(inicio + S)), [("en0", 0, 0)]);
    }

    #[test]
    fn mantem_placa_real_sem_trafego_com_lo_no_nome() {
        let inicio = Instant::now();
        let mut rede = estado(
            vec![("wlo1", 0, 0), ("Local Area Connection", 0, 0)],
            vec![],
            inicio,
        );

        assert_eq!(
            taxas(&rede.coletar_em(inicio + S)),
            [("wlo1", 0, 0), ("Local Area Connection", 0, 0)]
        );
    }

    #[test]
    fn reconhece_o_loopback_de_cada_sistema_pelo_nome_exato() {
        let inicio = Instant::now();
        let mut rede = estado(
            vec![("lo", 0, 0), ("lo0", 0, 0), ("Loopback Pseudo-Interface 1", 0, 0)],
            vec![],
            inicio,
        );

        assert!(rede.coletar_em(inicio + S).is_empty());
    }

    fn rede(nome: &str, down_bps: u64, up_bps: u64, total_mb: f64) -> MetricaRede {
        MetricaRede { interface: nome.into(), down_bps, up_bps, down_mb_total: total_mb, up_mb_total: 0.0 }
    }

    #[test]
    fn principal_ignora_filtro_de_driver_com_a_rede_parada() {
        let redes = [
            rede("Ethernet-ExitLag NDIS LightWeight Filter-0000", 0, 0, 0.0),
            rede("Ethernet-WFP Native MAC Layer LightWeight Filter-0000", 0, 0, 0.0),
            rede("Ethernet", 0, 0, 500.0),
        ];
        assert_eq!(principal(&redes).unwrap().interface, "Ethernet");
    }

    #[test]
    fn principal_virtual_com_trafego_nao_vence_a_fisica() {
        let redes = [rede("vEthernet (WSL)", 9_000, 0, 1.0), rede("Wi-Fi", 10, 0, 1.0)];
        assert_eq!(principal(&redes).unwrap().interface, "Wi-Fi");
    }

    #[test]
    fn principal_empate_de_trafego_vai_para_o_maior_acumulado() {
        let redes = [rede("Wi-Fi", 0, 0, 100.0), rede("Ethernet", 0, 0, 900.0)];
        assert_eq!(principal(&redes).unwrap().interface, "Ethernet");
    }

    #[test]
    fn principal_com_todas_virtuais_nao_filtra_e_sem_redes_e_none() {
        let redes = [rede("Teredo Tunneling Pseudo-Interface", 5, 0, 0.0), rede("WAN Miniport (IP)", 50, 0, 0.0)];
        assert_eq!(principal(&redes).unwrap().interface, "WAN Miniport (IP)");
        assert!(principal(&[]).is_none());
    }

    #[test]
    fn reconhece_os_nomes_virtuais_do_windows_sem_pegar_placa_real() {
        for n in ["vEthernet (Default Switch)", "VMware Network Adapter VMnet1", "VirtualBox Host-Only", "Ethernet 2-Npcap Packet Driver (NPCAP)-0000", "Bluetooth Device (Personal Area Network)", "isatap.{ABC}", "NordLynx VPN"] {
            assert!(nome_e_virtual(n), "{n}");
        }
        for n in ["Ethernet", "Wi-Fi", "wlo1", "en0", "Realtek Gaming 2.5GbE Family Controller"] {
            assert!(!nome_e_virtual(n), "{n}");
        }
    }

    // Fonte real, só leitura: parte da lista vazia, como se toda interface surgisse depois
    #[test]
    fn atualizar_inclui_interface_que_ainda_nao_estava_na_lista() {
        let mut fonte = Networks::new();

        fonte.atualizar();

        assert!(!fonte.contadores().is_empty());
    }

    #[test]
    fn interface_que_volta_depois_de_sumir_comeca_em_zero() {
        let inicio = Instant::now();
        let mut rede = estado(
            vec![("utun3", 1_000, 1_000)],
            vec![vec![], vec![("utun3", 9_000_000, 9_000_000)]],
            inicio,
        );

        rede.coletar_em(inicio + S);

        assert_eq!(taxas(&rede.coletar_em(inicio + 2 * S)), [("utun3", 0, 0)]);
    }

    #[test]
    fn sistema_sem_interfaces_ou_que_as_perdeu_devolve_lista_vazia() {
        let inicio = Instant::now();
        let mut vazia = estado(vec![], vec![], inicio);
        let mut perdeu = estado(vec![("en0", 10, 10)], vec![vec![]], inicio);

        assert!(vazia.coletar_em(inicio + S).is_empty());
        assert!(perdeu.coletar_em(inicio + S).is_empty());
    }
}
