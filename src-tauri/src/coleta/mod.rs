pub mod adlx_leitor;
pub mod coletor;
pub mod cpu;
pub mod cpu_alternativa;
pub mod cpu_nt;
pub mod disco;
pub mod gpu;
pub mod gpu_uso;
pub mod nvml_leitor;
#[cfg(target_os = "macos")]
pub(crate) mod gpu_macos;
pub mod ram;
pub mod rede;
pub mod registro;
mod sensor;
pub mod sensores_helper;
pub mod wmi_leitor;
