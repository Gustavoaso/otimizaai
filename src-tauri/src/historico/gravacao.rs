//! Tarefa periódica do histórico: coleta, grava e apaga o que passou de 24 h.

use super::db::Db;
use crate::EstadoColeta;
use crate::alertas::{Alertas, Aviso};
use crate::coleta::coletor::Leituras;
use crate::limiares::Limiares;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub const RETENCAO_SEGUNDOS: i64 = 86_400; // RN02
const INTERVALO_COLETA: Duration = Duration::from_secs(1); // RN01
// PREMISSA: apagar a cada 10 min basta (o banco guarda no máximo 24 h e 10 min). A cada
// segundo seria desperdício: o DELETE por timestamp percorre a tabela inteira (RN11)
const INTERVALO_PURGA: Duration = Duration::from_secs(600);
// PREMISSA: 5 s entre um pânico e o recomeço evitam girar em laço quando a falha se repete
const INTERVALO_REINICIO: Duration = Duration::from_secs(5);
// PREMISSA: 10 s sem ciclo concluído é travamento: o dobro da validade da leitura (RN15, 5 s), então
// o app já mostra a falha antes de a thread ser trocada, e folgado para um disco ou sensor lento
const LIMITE_TRAVAMENTO: Duration = Duration::from_secs(10);
const SONDAGEM: Duration = Duration::from_secs(1);

/// Sinal entre a supervisão e a thread de coleta: a thread marca que está viva e a
/// supervisão pode dispensá-la
struct Vigia {
    batimento: Mutex<Instant>,
    dispensada: AtomicBool,
}

impl Vigia {
    fn new() -> Self {
        Vigia { batimento: Mutex::new(Instant::now()), dispensada: AtomicBool::new(false) }
    }

    fn bater(&self) {
        *self.batimento.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    fn parada_ha(&self) -> Duration {
        self.batimento.lock().unwrap_or_else(|e| e.into_inner()).elapsed()
    }

    fn dispensada(&self) -> bool {
        self.dispensada.load(Ordering::Relaxed)
    }
}

pub fn iniciar(app: AppHandle) {
    std::thread::spawn(move || {
        // Ficam fora da thread de coleta: o recomeço não repete notificação nem a purga
        let alertas = Arc::new(Mutex::new(Alertas::default()));
        let ultima_purga = Arc::new(Mutex::new(Instant::now())); // o app já apagou ao abrir
        let mut ja_rodou = false;
        let lancar = move |vigia: Arc<Vigia>| {
            let app = app.clone();
            let alertas = alertas.clone();
            let ultima_purga = ultima_purga.clone();
            // A primeira coleta usa o coletor criado ao abrir; as seguintes, um novo
            let reiniciar = std::mem::replace(&mut ja_rodou, true);
            std::thread::spawn(move || {
                let estado = app.state::<EstadoColeta>();
                if reiniciar {
                    // Pânico pode ter deixado o coletor pela metade; travamento o deixou preso
                    estado.reiniciar_coletor();
                }
                let mut enviar = |aviso: &Aviso| {
                    app.notification().builder().title(&aviso.titulo).body(&aviso.texto).show()
                };
                while !vigia.dispensada() {
                    vigia.bater();
                    // Espera antes de ler: CPU e rede precisam de um intervalo para a diferença
                    std::thread::sleep(INTERVALO_COLETA);
                    // Dispensada durante uma leitura travada que enfim voltou: não publica
                    if vigia.dispensada() {
                        return;
                    }
                    let agora = Instant::now();
                    let mut purga = *ultima_purga.lock().unwrap_or_else(|e| e.into_inner());
                    let leituras = ciclo(&estado, &mut purga, agora);
                    *ultima_purga.lock().unwrap_or_else(|e| e.into_inner()) = purga;
                    vigia.bater();
                    // Depois do ciclo, já sem o banco preso; o limite vale desde a gravação da tela (RN18)
                    let limiares = *estado.limiares.lock().unwrap_or_else(|e| e.into_inner());
                    let mut alertas = alertas.lock().unwrap_or_else(|e| e.into_inner());
                    avisar(&mut alertas, &leituras, &limiares, agora, &mut enviar);
                }
            })
        };
        supervisionar(lancar, LIMITE_TRAVAMENTO, SONDAGEM, std::thread::sleep);
    });
}

/// Recomeça a coleta depois de um pânico (a thread terminou) ou de um travamento (sem batimento
/// por `limite`), esperando `INTERVALO_REINICIO`. Enquanto isso vale a RN15. A thread travada não
/// pode ser encerrada: fica abandonada, dispensada, e sai sozinha se a leitura voltar. Retorna
/// só se a thread terminar sem pânico, o que a coleta real nunca faz.
fn supervisionar(
    mut lancar: impl FnMut(Arc<Vigia>) -> JoinHandle<()>,
    limite: Duration,
    sondagem: Duration,
    mut esperar: impl FnMut(Duration),
) {
    loop {
        let vigia = Arc::new(Vigia::new());
        let thread = lancar(vigia.clone());
        loop {
            if thread.is_finished() {
                if thread.join().is_ok() {
                    return;
                }
                eprintln!("A coleta falhou; recomeçando em {} s", INTERVALO_REINICIO.as_secs());
                break;
            }
            if vigia.parada_ha() > limite {
                vigia.dispensada.store(true, Ordering::Relaxed);
                eprintln!("A coleta travou; recomeçando em {} s", INTERVALO_REINICIO.as_secs());
                break;
            }
            std::thread::sleep(sondagem);
        }
        esperar(INTERVALO_REINICIO);
    }
}

fn ciclo(estado: &EstadoColeta, ultima_purga: &mut Instant, agora: Instant) -> Leituras {
    // Publica antes de pegar o banco: banco lento não envelhece a leitura da tela
    let leituras = estado.amostrar();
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
    leituras
}

fn avisar<E: std::fmt::Display>(
    alertas: &mut Alertas,
    leituras: &Leituras,
    limiares: &Limiares,
    agora: Instant,
    enviar: &mut impl FnMut(&Aviso) -> Result<(), E>,
) {
    for aviso in alertas.avaliar(leituras, limiares, agora) {
        // Notificação que falha não para a coleta nem as demais, e não é repetida a cada segundo
        if let Err(erro) = enviar(&aviso) {
            eprintln!("Não foi possível enviar a notificação \"{}\": {erro}", aviso.titulo);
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
    let rede = crate::coleta::rede::principal(&l.redes);
    // O Rust mede bytes por segundo; a série é em megabits por segundo
    let mbps = |bytes_por_segundo: u64| bytes_por_segundo as f64 * 8.0 / 1_000_000.0;

    [
        ("cpu_uso", l.cpu.uso_total.map(f64::from)),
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

    fn disco(total_gb: f64, uso_pct: f32) -> MetricaDisco {
        MetricaDisco {
            nome: "disco".into(),
            ponto_montagem: "/".into(),
            usado_gb: 0.0,
            total_gb,
            uso_pct,
            tipo: "SSD".into(),
            saude: StatusSaude::Ok,
            leitura_mb_s: None,
            escrita_mb_s: None,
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
                uso_total: Some(55.0),
                uso_por_nucleo: vec![55.0],
                uso_motivo: None,
                uso_detalhe_tecnico: None,
                uso_fonte: "sysinfo".into(),
                frequencia_mhz: 3200,
                temperatura_c: Some(70.0),
                temperatura_motivo: None,
                num_nucleos_fisicos: 1,
                num_nucleos_logicos: 1,
            },
            gpu: MetricaGpu {
                uso_pct: Some(23.0),
                uso_motivo: None,
                uso_detalhe_tecnico: None,
                temperatura_c: Some(61.0),
                temperatura_motivo: None,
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
    fn falha_ao_notificar_nao_interrompe_nem_repete() {
        let mut l = leituras();
        l.cpu.uso_total = Some(95.0);
        l.ram.uso_pct = 95.0;
        let mut alertas = Alertas::default();
        let mut tentativas = Vec::new();
        let mut enviar = |aviso: &Aviso| {
            tentativas.push(aviso.titulo.clone());
            Err("sem serviço de notificação")
        };
        let agora = Instant::now();

        // O maior volume está em 68%; o de 99% não é o principal e não notifica
        avisar(&mut alertas, &l, &Limiares::default(), agora, &mut enviar);
        avisar(&mut alertas, &l, &Limiares::default(), agora + Duration::from_secs(1), &mut enviar);

        assert_eq!(tentativas, ["Crítico: uso da CPU", "Crítico: uso da RAM"]);
    }

    #[test]
    fn notificacao_usa_o_limiar_editado() {
        let mut l = leituras();
        l.cpu.uso_total = Some(65.0);
        l.gpu.temperatura_c = Some(88.0);
        let mut textos = Vec::new();
        let mut enviar = |aviso: &Aviso| {
            textos.push(aviso.texto.clone());
            Ok::<(), String>(())
        };
        let agora = Instant::now();

        // Padrões (CPU 90%, GPU 85 °C): só a GPU está acima
        avisar(&mut Alertas::default(), &l, &Limiares::default(), agora, &mut enviar);
        // Limiares editados: CPU passa a notificar em 60%; a GPU, em 95 °C, deixa de notificar
        let editados = Limiares { cpu_uso: 60.0, gpu_temperatura: 95.0, ..Limiares::default() };
        avisar(&mut Alertas::default(), &l, &editados, agora, &mut enviar);

        assert_eq!(
            textos,
            [
                "GPU em 88°C — acima do limite configurado de 85°C",
                "CPU em 65% — acima do limite configurado de 60%",
            ]
        );
    }

    #[test]
    fn panico_reinicia_a_coleta_apos_a_espera_sem_repetir_alerta() {
        let mut l = leituras();
        l.cpu.uso_total = Some(95.0);
        let alertas = Arc::new(Mutex::new(Alertas::default()));
        let enviados = Arc::new(Mutex::new(0));
        let mut execucoes = 0;
        let mut esperas = Vec::new();

        supervisionar(
            |_| {
                execucoes += 1;
                let (alertas, enviados, l) = (alertas.clone(), enviados.clone(), l.clone());
                let n = execucoes;
                std::thread::spawn(move || {
                    avisar(&mut alertas.lock().unwrap(), &l, &Limiares::default(), Instant::now(), &mut |_: &Aviso| {
                        *enviados.lock().unwrap() += 1;
                        Ok::<(), String>(())
                    });
                    if n < 3 {
                        panic!("sensor falhou (de propósito, no teste)");
                    }
                })
            },
            Duration::from_secs(10),
            Duration::from_millis(1),
            |espera| esperas.push(espera),
        );

        assert_eq!(execucoes, 3);
        assert_eq!(esperas, vec![Duration::from_secs(5); 2]);
        // O estado dos alertas atravessa o reinício
        assert_eq!(*enviados.lock().unwrap(), 1);
    }

    #[test]
    fn leitura_travada_sem_panico_reinicia_a_coleta() {
        let mut execucoes = 0;
        let mut esperas = Vec::new();
        // Enquanto `solta` existir, a leitura simulada não volta
        let (solta, presa) = std::sync::mpsc::channel::<()>();
        let mut presa = Some(presa);
        let mut vigias = Vec::new();

        supervisionar(
            |vigia| {
                execucoes += 1;
                vigias.push(vigia.clone());
                if execucoes == 1 {
                    // Leitura de sensor que não volta: sem pânico, sem batimento
                    let presa = presa.take().unwrap();
                    std::thread::spawn(move || {
                        let _ = presa.recv();
                    })
                } else {
                    std::thread::spawn(|| {})
                }
            },
            Duration::from_millis(20),
            Duration::from_millis(1),
            |espera| esperas.push(espera),
        );
        drop(solta);

        assert_eq!(execucoes, 2);
        assert_eq!(esperas, vec![Duration::from_secs(5)]);
        // A thread abandonada é avisada para não publicar mais nada
        assert!(vigias[0].dispensada());
        assert!(!vigias[1].dispensada());
    }

    // Com `panic = "abort"` o pânico fecha o app antes de a supervisão agir
    #[test]
    fn build_de_release_permite_capturar_o_panico() {
        let manifesto = include_str!("../../Cargo.toml");
        assert!(!manifesto.lines().any(|linha| linha.replace(' ', "") == "panic=\"abort\""));
    }

    #[test]
    fn ciclo_grava_sem_ui_e_apaga_os_antigos_so_apos_o_intervalo() {
        let db = Db::abrir(Path::new(":memory:")).unwrap();
        let estado = EstadoColeta::new(Coletor::new(), db);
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
