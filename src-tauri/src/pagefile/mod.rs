//! Arquivo de paginação (pagefile), só diagnóstico (RN24c.3). A regra é pura e testável em qualquer
//! sistema (`regras`); `leitura` fala com o WMI, só no Windows, atrás da interface `LeitorPagefile`
//! (os testes usam uma versão falsa). Nada aqui altera o pagefile, e nenhum command aceita argumento da tela.

pub mod comandos;
pub mod leitura;
pub mod regras;
