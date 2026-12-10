pub mod coletor;
pub mod cpu;
pub mod disco;
pub mod gpu;
#[cfg(target_os = "macos")]
mod gpu_macos;
pub mod ram;
pub mod rede;
mod sensor;
