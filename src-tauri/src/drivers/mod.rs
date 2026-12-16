//! Drivers instalados, só leitura (RN24c.1, RN10). A regra é pura e testável em qualquer sistema
//! (`regras`: categoria, link oficial, data, seleção); só `leitura` fala com o WMI, e só no Windows.
//! Nada aqui baixa, instala ou altera um driver, e nenhum command aceita argumento da tela.

pub mod comandos;
pub mod leitura;
pub mod regras;
