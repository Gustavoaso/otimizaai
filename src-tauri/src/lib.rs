mod coleta;

use coleta::cpu::MetricaCpu;
use coleta::disco::MetricaDisco;
use coleta::gpu::MetricaGpu;
use coleta::ram::MetricaRam;
use coleta::rede::MetricaRede;
use sysinfo::{Components, System};
use std::sync::Mutex;
use tauri::State;

pub struct EstadoColeta {
    pub sys: Mutex<System>,
    pub components: Mutex<Components>,
    pub rede: Mutex<coleta::rede::EstadoRede>,
}

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn get_metricas_cpu(estado: State<EstadoColeta>) -> MetricaCpu {
    let mut sys = estado.sys.lock().unwrap();
    let mut components = estado.components.lock().unwrap();
    coleta::cpu::coletar(&mut sys, &mut components)
}

#[tauri::command]
fn get_metricas_gpu(estado: State<EstadoColeta>) -> MetricaGpu {
    let mut components = estado.components.lock().unwrap();
    coleta::gpu::coletar(&mut components)
}

#[tauri::command]
fn get_metricas_ram(estado: State<EstadoColeta>) -> MetricaRam {
    let mut sys = estado.sys.lock().unwrap();
    coleta::ram::coletar(&mut sys)
}

#[tauri::command]
fn get_metricas_disco() -> Vec<MetricaDisco> {
    coleta::disco::coletar()
}

#[tauri::command]
fn get_metricas_rede(estado: State<EstadoColeta>) -> Vec<MetricaRede> {
    let mut rede = estado.rede.lock().unwrap();
    rede.coletar()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(EstadoColeta {
            sys: Mutex::new(System::new_all()),
            components: Mutex::new(Components::new_with_refreshed_list()),
            rede: Mutex::new(coleta::rede::EstadoRede::new()),
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, get_metricas_cpu, get_metricas_gpu, get_metricas_ram, get_metricas_disco, get_metricas_rede])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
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
