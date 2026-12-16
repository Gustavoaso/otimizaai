//! DNS por adaptador, só no Windows (RN24c.2, RN07, D-053). A lista de servidores é fechada
//! (`regras`), a tela manda só o GUID do adaptador e um servidor dessa lista (`servico`), e a troca
//! roda num processo elevado que o próprio programa reabre e que fica vivo contando 60 s
//! (`elevado`). O que toca o Windows de verdade fica em `windows`, atrás das interfaces de
//! `interfaces` e `servico::ElevadorDns`, que têm versão falsa nos testes. O app nunca testa a rede (RN08).

pub mod comandos;
pub mod elevado;
pub mod interfaces;
pub mod regras;
pub mod servico;
#[cfg(windows)]
mod windows;

use interfaces::{AplicadorDns, LeitorDns};
use servico::ElevadorDns;

pub fn leitor_do_sistema() -> Box<dyn LeitorDns> {
    #[cfg(windows)]
    return Box::new(windows::LeitorWindows);
    #[cfg(not(windows))]
    return Box::new(SoWindows);
}

pub fn aplicador_do_sistema() -> Box<dyn AplicadorDns> {
    #[cfg(windows)]
    return Box::new(windows::AplicadorWindows);
    #[cfg(not(windows))]
    return Box::new(SoWindows);
}

pub fn elevador_do_sistema() -> Box<dyn ElevadorDns> {
    #[cfg(windows)]
    return Box::new(windows::ElevadorDnsPowerShell);
    #[cfg(not(windows))]
    return Box::new(SoWindows);
}

/// Mac, Linux e outros: existe só para o projeto compilar; o DNS não existe nestes sistemas
#[cfg(not(windows))]
struct SoWindows;

#[cfg(not(windows))]
const SO_WINDOWS: &str = "O DNS só pode ser trocado no Windows.";

#[cfg(not(windows))]
impl LeitorDns for SoWindows {
    fn adaptadores(&self) -> Result<Vec<regras::Adaptador>, String> {
        Err(SO_WINDOWS.into())
    }
}

#[cfg(not(windows))]
impl AplicadorDns for SoWindows {
    fn definir(&self, _: u32, _: &regras::ConfigDns) -> Result<(), String> {
        Err(SO_WINDOWS.into())
    }
}

#[cfg(not(windows))]
impl ElevadorDns for SoWindows {
    fn executar(&self, _: &regras::PedidoDns) -> crate::otimizacoes::avancado::elevacao::ResultadoElevacao {
        crate::otimizacoes::avancado::elevacao::ResultadoElevacao::NaoIniciou(SO_WINDOWS.into())
    }
}
