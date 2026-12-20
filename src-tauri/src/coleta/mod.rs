pub mod coletor;
pub mod cpu;
pub mod disco;
pub mod gpu;
pub mod gpu_uso;
#[cfg(target_os = "macos")]
pub(crate) mod gpu_macos;
pub mod ram;
pub mod rede;
mod sensor;
