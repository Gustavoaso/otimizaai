//! Modo mínimo de processos (RN24d, D-080): desativa serviços de uma lista fechada (`itens`) mudando
//! só o `Start` no registro, com administrador, e vale após reiniciar. Segue o desenho do Avançado:
//! plano no backend, confirmação, processo elevado que o próprio programa reabre (`elevacao`),
//! releitura antes de dizer "aplicado" (`servico`) e Desfazer. Só o `windows` toca o Windows; o
//! registro da máquina é o do Avançado, e os dois são falsos nos testes.

pub mod comandos;
pub mod elevacao;
pub mod itens;
pub mod servico;
#[cfg(windows)]
mod windows;

use elevacao::ElevadorMinimo;

pub fn elevador_do_sistema() -> Box<dyn ElevadorMinimo> {
    #[cfg(windows)]
    return Box::new(windows::ElevadorPowerShell);
    #[cfg(not(windows))]
    return Box::new(SoWindows);
}

/// Mac, Linux e outros: existe só para o projeto compilar; o Modo mínimo não existe nestes sistemas
#[cfg(not(windows))]
struct SoWindows;

#[cfg(not(windows))]
impl ElevadorMinimo for SoWindows {
    fn executar(&self, _: &elevacao::PedidoMinimo) -> crate::otimizacoes::avancado::elevacao::ResultadoElevacao {
        crate::otimizacoes::avancado::elevacao::ResultadoElevacao::NaoIniciou("O Modo mínimo só existe no Windows.".into())
    }
}
