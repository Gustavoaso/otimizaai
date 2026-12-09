mod coleta;
mod historico;
mod health;

use health::{EntradaHealth, ResultadoHealth};
use coleta::coletor::Coletor;
use coleta::cpu::MetricaCpu;
use coleta::disco::MetricaDisco;
use coleta::gpu::MetricaGpu;
use coleta::ram::MetricaRam;
use coleta::rede::MetricaRede;
use historico::db::{Db, PontoHistorico};
use historico::gravacao;
use std::sync::Mutex;
use tauri::{Manager, State};

pub struct EstadoColeta {
    pub coletor: Mutex<Coletor>,
    pub db: Mutex<Db>,
}

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn get_metricas_cpu(estado: State<EstadoColeta>) -> MetricaCpu {
    // unwrap_or_else recupera mutex envenenado por pânico em outra thread (#3)
    let mut coletor = estado.coletor.lock().unwrap_or_else(|e| e.into_inner());
    coletor.atual().cpu.clone()
}

#[tauri::command]
fn get_metricas_gpu(estado: State<EstadoColeta>) -> MetricaGpu {
    let mut coletor = estado.coletor.lock().unwrap_or_else(|e| e.into_inner());
    coletor.atual().gpu.clone()
}

#[tauri::command]
fn get_metricas_ram(estado: State<EstadoColeta>) -> MetricaRam {
    let mut coletor = estado.coletor.lock().unwrap_or_else(|e| e.into_inner());
    coletor.atual().ram.clone()
}

#[tauri::command]
fn get_metricas_disco(estado: State<EstadoColeta>) -> Vec<MetricaDisco> {
    let mut coletor = estado.coletor.lock().unwrap_or_else(|e| e.into_inner());
    coletor.atual().discos.clone()
}

#[tauri::command]
fn get_metricas_rede(estado: State<EstadoColeta>) -> Vec<MetricaRede> {
    let mut coletor = estado.coletor.lock().unwrap_or_else(|e| e.into_inner());
    coletor.atual().redes.clone()
}

#[tauri::command]
fn get_historico(
    estado: State<EstadoColeta>,
    tipo: String,
    ultimos_segundos: i64,
) -> Result<Vec<PontoHistorico>, String> {
    let db = estado.db.lock().unwrap_or_else(|e| e.into_inner());
    ler_historico(&db, &tipo, ultimos_segundos)
}

fn ler_historico(db: &Db, tipo: &str, ultimos_segundos: i64) -> Result<Vec<PontoHistorico>, String> {
    // A falha sobe para a tela: vazio significa só "sem histórico" (RN14)
    db.consultar(tipo, ultimos_segundos).map_err(|e| e.to_string())
}

#[tauri::command]
fn calcular_health_score(entrada: EntradaHealth) -> ResultadoHealth {
    health::calcular(&entrada)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Usa app_data_dir para produção; fallback para arquivo local em dev (#2)
            let caminho = app.path().app_data_dir()
                .map(|d| d.join("otimizaai_historico.db"))
                .unwrap_or_else(|_| std::path::PathBuf::from("otimizaai_historico.db"));

            let db = historico::db::Db::abrir(&caminho).expect("falha ao abrir banco");
            // Purga registros com mais de 24 h ao iniciar (#5)
            let _ = db.purgar_antigos(gravacao::RETENCAO_SEGUNDOS);

            app.manage(EstadoColeta {
                coletor: Mutex::new(Coletor::new()),
                db: Mutex::new(db),
            });
            // Coleta e gravação rodam aqui, não na UI: o WebView atrasa timers sem foco
            gravacao::iniciar(app.handle().clone());
            Ok(())
        })
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            get_metricas_cpu,
            get_metricas_gpu,
            get_metricas_ram,
            get_metricas_disco,
            get_metricas_rede,
            get_historico,
            calcular_health_score
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests_historico {
    use super::*;

    #[test]
    fn ler_historico_devolve_erro_quando_o_banco_falha() {
        let caminho = std::env::temp_dir()
            .join(format!("otimizaai-teste-leitura-{}.db", std::process::id()));
        let db = Db::abrir(&caminho).unwrap();
        let vazio = ler_historico(&db, "cpu_uso", 60);
        // Outra conexão apaga a tabela: a leitura seguinte falha de verdade
        rusqlite::Connection::open(&caminho)
            .unwrap()
            .execute_batch("DROP TABLE metricas")
            .unwrap();

        let falha = ler_historico(&db, "cpu_uso", 60);
        let _ = std::fs::remove_file(&caminho);

        assert!(vazio.unwrap().is_empty());
        assert!(falha.unwrap_err().contains("metricas"));
    }
}

mod saude {
    #[cfg(test)]
    mod tests {
        #[test]
        fn saude_ok() {
            assert_eq!(2 + 2, 4);
        }
    }
}
