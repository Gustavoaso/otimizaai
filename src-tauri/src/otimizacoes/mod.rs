//! Otimizações, Liberar RAM, Avançado e Modo mínimo (RN20, RN24, RN24a, RN24b, RN24d). Regra pura e testável com versões falsas do
//! sistema; só `sistema`/`comandos` conhecem Windows, macOS e Tauri. A tela nunca manda comando,
//! caminho ou valor: só ids de listas fechadas que o backend gerou (D-035).

pub mod ajustes;
pub mod avancado;
pub mod comandos;
pub mod desfazer;
pub mod inicializacao;
pub mod modo_minimo;
pub mod perfis;
pub mod ram;
pub mod registro;
pub mod sistema;
pub mod tipos;
