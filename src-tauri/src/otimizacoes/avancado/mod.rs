//! Avançado (RN24b, D-046): ações que exigem administrador, só no Windows. A lista é fechada
//! (`itens`), o plano nasce no backend e a tela manda só o id dele (`servico`), e a ação roda num
//! processo elevado que o próprio programa reabre (`elevacao`). O código que toca o Windows de
//! verdade fica em `windows` e atrás das interfaces `RegistroMaquina` e `Elevador`, que têm versão
//! falsa nos testes.

pub mod comandos;
pub mod elevacao;
pub mod itens;
pub mod servico;
#[cfg(windows)]
mod windows;

use elevacao::Elevador;
use itens::RegistroMaquina;

pub fn registro_da_maquina() -> Box<dyn RegistroMaquina> {
    #[cfg(windows)]
    return Box::new(windows::RegistroWindows);
    #[cfg(not(windows))]
    return Box::new(SoWindows);
}

pub fn elevador_do_sistema() -> Box<dyn Elevador> {
    #[cfg(windows)]
    return Box::new(windows::ElevadorPowerShell);
    #[cfg(not(windows))]
    return Box::new(SoWindows);
}

/// Mac, Linux e outros: existe só para o projeto compilar; o Avançado não existe nestes sistemas
#[cfg(not(windows))]
struct SoWindows;

#[cfg(not(windows))]
impl RegistroMaquina for SoWindows {
    fn ler(&self, _: &str, _: &str) -> Result<Option<u32>, String> {
        Err("O Avançado só existe no Windows.".into())
    }
    fn escrever(&self, _: &str, _: &str, _: Option<u32>) -> Result<(), String> {
        Err("O Avançado só existe no Windows.".into())
    }
}

#[cfg(not(windows))]
impl Elevador for SoWindows {
    fn executar(&self, _: &elevacao::PedidoElevado) -> elevacao::ResultadoElevacao {
        elevacao::ResultadoElevacao::NaoIniciou("O Avançado só existe no Windows.".into())
    }
}
