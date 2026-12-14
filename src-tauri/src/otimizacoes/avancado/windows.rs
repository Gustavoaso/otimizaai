//! O único lugar do Avançado que toca o Windows de verdade: registro da máquina (HKLM) e o
//! PowerShell que pede o UAC. Fino de propósito; as regras estão em `itens`, `elevacao` e `servico`.
//! Nunca foi compilado nem rodado no Linux: precisa de conferência numa VM Windows (RN24b.7).

use super::elevacao::{Elevador, PedidoElevado, ResultadoElevacao, interpretar_saida, montar_script};
use super::itens::RegistroMaquina;
use std::os::windows::process::CommandExt;
use windows_registry::LOCAL_MACHINE;

const NAO_ENCONTRADO: i32 = 0x8007_0002_u32 as i32;
/// Não abre janela de console para o PowerShell
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct RegistroWindows;

impl RegistroMaquina for RegistroWindows {
    fn ler(&self, caminho: &str, nome: &str) -> Result<Option<u32>, String> {
        // `open` abre só para leitura: funciona sem administrador
        let chave = match LOCAL_MACHINE.open(caminho) {
            Ok(c) => c,
            Err(e) if e.code().0 == NAO_ENCONTRADO => return Ok(None),
            Err(e) => return Err(e.message()),
        };
        match chave.get_u32(nome) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.code().0 == NAO_ENCONTRADO => Ok(None),
            Err(e) => Err(e.message()),
        }
    }

    /// Só o processo elevado chama isto
    fn escrever(&self, caminho: &str, nome: &str, valor: Option<u32>) -> Result<(), String> {
        match valor {
            Some(v) => LOCAL_MACHINE.create(caminho).and_then(|c| c.set_u32(nome, v)).map_err(|e| e.message()),
            None => match LOCAL_MACHINE.options().read().write().open(caminho) {
                Ok(c) => match c.remove_value(nome) {
                    Err(e) if e.code().0 != NAO_ENCONTRADO => Err(e.message()),
                    _ => Ok(()),
                },
                // A chave inteira não existe: o valor já não existe
                Err(e) if e.code().0 == NAO_ENCONTRADO => Ok(()),
                Err(e) => Err(e.message()),
            },
        }
    }
}

/// Reabre o próprio programa pelo PowerShell com `Start-Process -Verb RunAs` e espera terminar
pub struct ElevadorPowerShell;

impl Elevador for ElevadorPowerShell {
    fn executar(&self, pedido: &PedidoElevado) -> ResultadoElevacao {
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => return ResultadoElevacao::NaoIniciou(format!("Não foi possível achar o programa: {e}")),
        };
        let script = match montar_script(&exe.to_string_lossy(), &pedido.argumentos()) {
            Ok(s) => s,
            Err(e) => return ResultadoElevacao::NaoIniciou(e),
        };
        // PREMISSA: o PowerShell do Windows fica em %SystemRoot%\System32\WindowsPowerShell\v1.0
        // (caminho completo: não depende do PATH)
        let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let powershell = format!("{raiz}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        match std::process::Command::new(powershell)
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            Ok(saida) => interpretar_saida(saida.status.code(), &pedido.id),
            Err(e) => ResultadoElevacao::NaoIniciou(format!("Não foi possível abrir o PowerShell: {e}")),
        }
    }
}
