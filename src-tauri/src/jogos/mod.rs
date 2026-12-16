//! "Vai rodar?" (RN26): compara o computador com os requisitos de um jogo do catálogo do app.
//! Catálogo e tabela de níveis ficam embutidos, sem rede (D-036). A regra é pura e testável
//! (`niveis`, `catalogo`, `comparar`); só `hardware` lê o sistema e `comandos` fala com a tela.

pub mod armazenamento;
pub mod benchmark;
pub mod catalogo;
pub mod comandos;
pub mod comparar;
pub mod hardware;
pub mod instalados;
pub mod medicao;
pub mod niveis;
pub mod presentmon;
pub mod sha256;
pub mod tipos;
