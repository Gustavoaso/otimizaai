//! O único lugar do Modo mínimo que abre o processo elevado de verdade (PowerShell com `-Verb RunAs`)
//! e que chama o `sc.exe` (D-085).
//! O registro da máquina é o mesmo do Avançado (`avancado::registro_da_maquina`). Fino de propósito;
//! as regras estão em `itens`, `elevacao` e `servico`. Nunca foi compilado nem rodado no Linux:
//! precisa de conferência numa VM Windows (RN24d.7).

use super::elevacao::{ElevadorMinimo, MARCA_ELEVADO, PedidoMinimo, interpretar_codigo};
use super::itens::servico_da_lista;
use super::servicos::{EstadoServico, ServicosWindows, interpretar_consulta};
use crate::otimizacoes::avancado::elevacao::{ResultadoElevacao, argumento_seguro, montar_script_com_codigo};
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
        let script = match montar_script_com_codigo(MARCA_ELEVADO, &exe.to_string_lossy(), &pedido.argumentos(), argumento_seguro) {
            Ok(s) => s,
            Err(e) => return ResultadoElevacao::NaoIniciou(e),
        };
        // PREMISSA: o PowerShell do Windows fica em %SystemRoot%\System32\WindowsPowerShell\v1.0
        // (caminho completo: não depende do PATH)
        let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let powershell = format!("{raiz}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        match std::process::Command::new(powershell).args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(CREATE_NO_WINDOW).output() {
            // 223 = o usuário cancelou o UAC (mesmo contrato do Avançado); 10 + o código do processo elevado
            Ok(saida) => interpretar_codigo(saida.status.code()),
            Err(e) => ResultadoElevacao::NaoIniciou(format!("Não foi possível abrir o PowerShell: {e}")),
        }
    }
}

/// Prazo e passo da espera por STOPPED/RUNNING depois do `sc stop`/`sc start`
/// PREMISSA: 15 s bastam para os serviços da lista; conferir em VM Windows
const PRAZO_ESPERA: std::time::Duration = std::time::Duration::from_secs(15);
const PASSO_ESPERA: std::time::Duration = std::time::Duration::from_millis(500);

/// `sc.exe` do Windows (caminho completo, não depende do PATH). Só aceita nomes da lista fechada
pub struct ServicosSc;

fn sc(args: &[&str]) -> Result<(String, Option<i32>), String> {
    let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let saida = std::process::Command::new(format!("{raiz}\\System32\\sc.exe"))
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Não foi possível abrir o sc.exe: {e}"))?;
    Ok((String::from_utf8_lossy(&saida.stdout).into_owned(), saida.status.code()))
}

fn da_lista(nome: &str) -> Result<(), String> {
    if servico_da_lista(nome) { Ok(()) } else { Err(format!("{nome} não está na lista fechada.")) }
}

impl ServicosSc {
    fn esperar(&self, nome: &str, alvo: EstadoServico) -> Result<(), String> {
        let inicio = std::time::Instant::now();
        loop {
            if self.estado(nome)? == alvo {
                return Ok(());
            }
            if inicio.elapsed() >= PRAZO_ESPERA {
                return Err(format!("{nome} não chegou ao estado esperado em {} s.", PRAZO_ESPERA.as_secs()));
            }
            std::thread::sleep(PASSO_ESPERA);
        }
    }
}

impl ServicosWindows for ServicosSc {
    fn estado(&self, nome: &str) -> Result<EstadoServico, String> {
        da_lista(nome)?;
        let (saida, codigo) = sc(&["query", nome])?;
        interpretar_consulta(&saida, codigo)
    }

    /// Sem `/y` e sem tocar nos dependentes: se o Windows recusar (ex.: código 1051), devolve o erro
    fn parar(&self, nome: &str) -> Result<(), String> {
        da_lista(nome)?;
        let (_, codigo) = sc(&["stop", nome])?;
        if codigo != Some(0) {
            return Err(format!("sc stop {nome} terminou com o código {codigo:?}."));
        }
        self.esperar(nome, EstadoServico::Parado)
    }

    fn iniciar(&self, nome: &str) -> Result<(), String> {
        da_lista(nome)?;
        let (_, codigo) = sc(&["start", nome])?;
        if codigo != Some(0) {
            return Err(format!("sc start {nome} terminou com o código {codigo:?}."));
        }
        self.esperar(nome, EstadoServico::Rodando)
    }
}
