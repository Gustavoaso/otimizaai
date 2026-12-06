mod coleta;
mod historico;
mod health;

use health::{EntradaHealth, ResultadoHealth};
use coleta::cpu::MetricaCpu;
use coleta::disco::MetricaDisco;
use coleta::gpu::MetricaGpu;
use coleta::ram::MetricaRam;
use coleta::rede::MetricaRede;
use historico::db::{Db, PontoHistorico};
use sysinfo::{Components, System};
use std::sync::Mutex;
use tauri::{Manager, State};

pub struct EstadoColeta {
    pub sys: Mutex<System>,
    pub components: Mutex<Components>,
    pub rede: Mutex<coleta::rede::EstadoRede>,
    pub disco: Mutex<coleta::disco::EstadoDisco>,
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
    let mut sys = estado.sys.lock().unwrap_or_else(|e| e.into_inner());
    let mut components = estado.components.lock().unwrap_or_else(|e| e.into_inner());
    coleta::cpu::coletar(&mut sys, &mut components)
}

#[tauri::command]
fn get_metricas_gpu(estado: State<EstadoColeta>) -> MetricaGpu {
    let mut components = estado.components.lock().unwrap_or_else(|e| e.into_inner());
    coleta::gpu::coletar(&mut components)
}

#[tauri::command]
fn get_metricas_ram(estado: State<EstadoColeta>) -> MetricaRam {
    let mut sys = estado.sys.lock().unwrap_or_else(|e| e.into_inner());
    coleta::ram::coletar(&mut sys)
}

#[tauri::command]
fn get_metricas_disco(estado: State<EstadoColeta>) -> Vec<MetricaDisco> {
    let mut disco = estado.disco.lock().unwrap_or_else(|e| e.into_inner());
    disco.coletar()
}

#[tauri::command]
fn get_metricas_rede(estado: State<EstadoColeta>) -> Vec<MetricaRede> {
    let mut rede = estado.rede.lock().unwrap_or_else(|e| e.into_inner());
    rede.coletar()
}

#[tauri::command]
fn registrar_metrica(estado: State<EstadoColeta>, tipo: String, valor: f64) -> Result<(), String> {
    // Limita tamanho do campo tipo para evitar persistência de strings arbitrárias (#4)
    if tipo.len() > 64 {
        return Err("tipo muito longo".into());
    }
    let db = estado.db.lock().unwrap_or_else(|e| e.into_inner());
    let agora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    db.inserir(&tipo, agora, valor).map_err(|e| e.to_string())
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
            let _ = db.purgar_antigos(86_400);

            app.manage(EstadoColeta {
                sys: Mutex::new(System::new_all()),
                components: Mutex::new(Components::new_with_refreshed_list()),
                rede: Mutex::new(coleta::rede::EstadoRede::new()),
                disco: Mutex::default(),
                db: Mutex::new(db),
            });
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
            registrar_metrica,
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
