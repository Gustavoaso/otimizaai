//! Testes ativos de rede (RN08, RN08a, D-059). Ping (latência de conexão TCP) e speed test de download (D-061).
//! Nada aqui roda sem o aval explícito da tela, o destino é fixo no Rust e o resultado nunca
//! alimenta o rollback da RN07 (que não testa a rede).

pub mod comandos;
pub mod download;
pub mod janelas;
pub mod ping;
pub mod regras;
