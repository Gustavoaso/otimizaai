//! O único lugar do Modo mínimo que abre o processo elevado de verdade (PowerShell com `-Verb RunAs`).
//! O registro da máquina é o mesmo do Avançado (`avancado::registro_da_maquina`). Fino de propósito;
//! as regras estão em `itens`, `elevacao` e `servico`. Nunca foi compilado nem rodado no Linux:
//! precisa de conferência numa VM Windows (RN24d.7).

use super::elevacao::{ElevadorMinimo, MARCA_ELEVADO, PedidoMinimo};
use crate::otimizacoes::avancado::elevacao::{ResultadoElevacao, argumento_seguro, montar_script_de};
use std::os::windows::process::CommandExt;

/// Não abre janela de console para o PowerShell
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Reabre o próprio programa pelo PowerShell com `Start-Process -Verb RunAs` e espera terminar
pub struct ElevadorPowerShell;

impl ElevadorMinimo for ElevadorPowerShell {
    fn executar(&self, pedido: &PedidoMinimo) -> ResultadoElevacao {
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => return ResultadoElevacao::NaoIniciou(format!("Não foi possível achar o programa: {e}")),
        };
        let script = match montar_script_de(MARCA_ELEVADO, &exe.to_string_lossy(), &pedido.argumentos(), argumento_seguro) {
            Ok(s) => s,
            Err(e) => return ResultadoElevacao::NaoIniciou(e),
        };
        // PREMISSA: o PowerShell do Windows fica em %SystemRoot%\System32\WindowsPowerShell\v1.0
        // (caminho completo: não depende do PATH)
        let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let powershell = format!("{raiz}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        match std::process::Command::new(powershell).args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(CREATE_NO_WINDOW).output() {
            // 223 = o usuário cancelou o UAC (mesmo contrato do Avançado); 0 = o processo elevado rodou até o fim
            Ok(saida) => match saida.status.code() {
                Some(223) => ResultadoElevacao::Negado,
                Some(0) => ResultadoElevacao::Executado { erro: None },
                Some(c) => ResultadoElevacao::NaoIniciou(format!("O PowerShell terminou com o código {c}.")),
                None => ResultadoElevacao::NaoIniciou("O PowerShell foi encerrado antes de terminar.".into()),
            },
            Err(e) => ResultadoElevacao::NaoIniciou(format!("Não foi possível abrir o PowerShell: {e}")),
        }
    }
}
