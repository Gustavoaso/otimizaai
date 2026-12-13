//! Limpeza de disco (RN23, RN23a, RN23b). Tudo é regra pura e testável, sem Tauri, menos `comandos`.
//! A tela nunca manda caminho: só ids de um plano gerado aqui (D-035).

pub mod alvos;
pub mod automatica;
pub mod comandos;
pub mod execucao;
pub mod lixeira;
pub mod plano;
pub mod registro;
pub mod regras;
pub mod tipos;
