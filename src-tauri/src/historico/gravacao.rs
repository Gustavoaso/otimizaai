//! Tarefa periódica do histórico: coleta, grava e apaga o que passou de 24 h.

use super::db::Db;
use crate::EstadoColeta;
use crate::coleta::coletor::Leituras;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

pub const RETENCAO_SEGUNDOS: i64 = 86_400; // RN02
const INTERVALO_COLETA: Duration = Duration::from_secs(1); // RN01
// PREMISSA: apagar a cada 10 min basta (o banco guarda no máximo 24 h e 10 min). A cada
// segundo seria desperdício: o DELETE por timestamp percorre a tabela inteira (RN11)
const INTERVALO_PURGA: Duration = Duration::from_secs(600);

pub fn iniciar(app: AppHandle) {
    std::thread::spawn(move || {
        let estado = app.state::<EstadoColeta>();
        let mut ultima_purga = Instant::now(); // o app já apagou ao abrir
        loop {
            // Espera antes de ler: CPU e rede precisam de um intervalo para a diferença
            std::thread::sleep(INTERVALO_COLETA);
            ciclo(&estado, &mut ultima_purga, Instant::now());
        }
    });
}

fn ciclo(estado: &EstadoColeta, ultima_purga: &mut Instant, agora: Instant) {
    // O coletor é solto antes de pegar o banco, para não segurar os commands
    let leituras = {
        let mut coletor = estado.coletor.lock().unwrap_or_else(|e| e.into_inner());
        coletor.amostrar().clone()
    };
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let db = estado.db.lock().unwrap_or_else(|e| e.into_inner());
    gravar(&db, &leituras, timestamp);
    if agora.duration_since(*ultima_purga) >= INTERVALO_PURGA {
        // Falhou: tenta de novo no próximo ciclo
        if db.purgar_antigos(RETENCAO_SEGUNDOS).is_ok() {
            *ultima_purga = agora;
        }
    }
}

fn gravar(db: &Db, leituras: &Leituras, timestamp: i64) {
    for (tipo, valor) in pontos(leituras) {
        // Um ponto perdido não derruba a tarefa; a leitura do histórico mostra o buraco
        let _ = db.inserir(tipo, timestamp, valor);
    }
}

/// O que vai para o histórico: só o que o sistema entregou de fato
fn pontos(l: &Leituras) -> Vec<(&'static str, f64)> {
    // Maior volume e interface mais ativa; no empate vale o primeiro, como no Dashboard
    let disco = l
        .discos
        .iter()
        .reduce(|maior, d| if d.total_gb > maior.total_gb { d } else { maior });
    let rede = l.redes.iter().reduce(|maior, r| {
        let trafego = |i: &crate::coleta::rede::MetricaRede| i.down_bps.saturating_add(i.up_bps);
        if trafego(r) > trafego(maior) { r } else { maior }
    });
    // O Rust mede bytes por segundo; a série é em megabits por segundo
    let mbps = |bytes_por_segundo: u64| bytes_por_segundo as f64 * 8.0 / 1_000_000.0;

    [
        ("cpu_uso", Some(f64::from(l.cpu.uso_total))),
        ("cpu_temp", l.cpu.temperatura_c.map(f64::from)),
        ("gpu_uso", l.gpu.uso_pct.map(f64::from)),
        ("gpu_temp", l.gpu.temperatura_c.map(f64::from)),
        ("ram_uso", Some(f64::from(l.ram.uso_pct))),
        ("disco_uso", disco.map(|d| f64::from(d.uso_pct))),
        ("rede_down_mbps", rede.map(|r| mbps(r.down_bps))),
        ("rede_up_mbps", rede.map(|r| mbps(r.up_bps))),
    ]
    .into_iter()
    // Sensor sem leitura pode vir como NaN, que não é um valor
    .filter_map(|(tipo, valor)| valor.filter(|v| v.is_finite()).map(|v| (tipo, v)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coleta::coletor::Coletor;
    use crate::coleta::cpu::MetricaCpu;
    use crate::coleta::disco::{MetricaDisco, StatusSaude};
    use crate::coleta::gpu::MetricaGpu;
    use crate::coleta::ram::MetricaRam;
    use crate::coleta::rede::MetricaRede;
    use std::path::Path;
    use std::sync::Mutex;

    fn disco(total_gb: f64, uso_pct: f32) -> MetricaDisco {
        MetricaDisco {
            nome: "disco".into(),
            ponto_montagem: "/".into(),
            usado_gb: 0.0,
            total_gb,
            uso_pct,
            tipo: "SSD".into(),
            saude: StatusSaude::Ok,
        }
    }

    fn rede(down_bps: u64, up_bps: u64) -> MetricaRede {
        MetricaRede {
            interface: "en0".into(),
            down_bps,
            up_bps,
            down_mb_total: 0.0,
            up_mb_total: 0.0,
        }
    }

    fn leituras() -> Leituras {
        Leituras {
            cpu: MetricaCpu {
                uso_total: 55.0,
                uso_por_nucleo: vec![55.0],
                frequencia_mhz: 3200,
                temperatura_c: Some(70.0),
                num_nucleos_fisicos: 1,
                num_nucleos_logicos: 1,
            },
            gpu: MetricaGpu {
                uso_pct: Some(23.0),
                temperatura_c: Some(61.0),
                vram_usada_mb: None,
                vram_total_mb: None,
                nome: None,
            },
            ram: MetricaRam {
                usada_mb: 1,
                total_mb: 2,
                uso_pct: 50.0,
                swap_usada_mb: 0,
                swap_total_mb: 0,
                swap_uso_pct: 0.0,
            },
            discos: vec![disco(100.0, 10.0), disco(500.0, 68.0), disco(500.0, 99.0)],
            redes: vec![rede(10, 10), rede(5_000_000, 1_000_000)],
        }
    }

    #[test]
    fn pontos_com_os_tipos_e_unidades_do_historico() {
        assert_eq!(
            pontos(&leituras()),
            vec![
                ("cpu_uso", 55.0),
                ("cpu_temp", 70.0),
                ("gpu_uso", 23.0),
                ("gpu_temp", 61.0),
                ("ram_uso", 50.0),
                ("disco_uso", 68.0),
                ("rede_down_mbps", 40.0),
                ("rede_up_mbps", 8.0),
            ]
        );
    }

    #[test]
    fn sem_leitura_nao_ha_ponto() {
        let mut l = leituras();
        l.cpu.temperatura_c = None;
        l.gpu.uso_pct = None;
        l.gpu.temperatura_c = Some(f32::NAN);
        l.discos.clear();
        l.redes.clear();

        let tipos: Vec<_> = pontos(&l).into_iter().map(|(tipo, _)| tipo).collect();

        assert_eq!(tipos, vec!["cpu_uso", "ram_uso"]);
    }

    #[test]
    fn ciclo_grava_sem_ui_e_apaga_os_antigos_so_apos_o_intervalo() {
        let estado = EstadoColeta {
            coletor: Mutex::new(Coletor::new()),
            db: Mutex::new(Db::abrir(Path::new(":memory:")).unwrap()),
        };
        let contar = |tipo: &str| {
            let db = estado.db.lock().unwrap();
            db.consultar(tipo, i64::from(u32::MAX)).unwrap().len()
        };
        estado.db.lock().unwrap().inserir("antigo", 1000, 1.0).unwrap();
        let inicio = Instant::now();
        let mut ultima_purga = inicio;

        ciclo(&estado, &mut ultima_purga, inicio + INTERVALO_PURGA - Duration::from_secs(1));
        assert_eq!(contar("ram_uso"), 1);
        assert_eq!(contar("cpu_uso"), 1);
        assert_eq!(contar("antigo"), 1);

        ciclo(&estado, &mut ultima_purga, inicio + INTERVALO_PURGA);
        assert_eq!(contar("antigo"), 0);
        assert_eq!(contar("ram_uso"), 2);
        assert_eq!(ultima_purga, inicio + INTERVALO_PURGA);
    }
}
