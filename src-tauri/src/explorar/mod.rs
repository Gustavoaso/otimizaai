//! Explorar disco (RN23, RN23a): varredura só de leitura, com lista e mapa de tamanhos.
//! `varredura` é a regra pura (sem Tauri); `comandos` liga a varredura à interface.

pub mod comandos;
pub mod nuvem;
pub mod recentes;
pub mod varredura;
