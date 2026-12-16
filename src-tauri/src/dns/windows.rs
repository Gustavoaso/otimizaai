//! O único lugar do DNS que toca o Windows de verdade: ler os adaptadores, gravar o DNS e abrir o
//! processo elevado, tudo pelo PowerShell. Fino de propósito; as regras estão em `regras`, `elevado`
//! e `servico`. Nunca foi compilado nem rodado no Linux: precisa de conferência numa VM Windows (RN24c.5).

use super::interfaces::{AplicadorDns, LeitorDns};
use super::regras::{Adaptador, ConfigDns, MARCA_DNS, PedidoDns, argumento_seguro, interpretar_leitura, script_definir};
use super::servico::ElevadorDns;
use crate::otimizacoes::avancado::elevacao::{ResultadoElevacao, montar_script_de};
use std::os::windows::process::CommandExt;

/// Não abre janela de console para o PowerShell
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// PREMISSA: Get-NetAdapter -Physical, Get-DnsClientServerAddress e Set-DnsClientServerAddress existem no
// Windows 10 e no 11 (módulos NetAdapter e DnsClient); adaptador elegível = físico, conectado (Up) e do tipo
// Ethernet (6) ou Wi-Fi (71). Se o DNS é manual vem do valor NameServer da interface no registro (leitura,
// sem administrador). A saída sai em ASCII (não ASCII vira \uXXXX) para não depender da página de código.
const SCRIPT_LEITURA: &str = r#"$ErrorActionPreference='Stop'; $lista=@(); foreach($a in @(Get-NetAdapter -Physical | Where-Object { $_.Status -eq 'Up' -and ($_.InterfaceType -eq 6 -or $_.InterfaceType -eq 71) })){ $g=[string]$a.InterfaceGuid; $ns=$null; try { $ns=(Get-ItemProperty -Path ('HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\'+$g) -Name NameServer -ErrorAction Stop).NameServer } catch {}; $s=@((Get-DnsClientServerAddress -InterfaceIndex $a.ifIndex -AddressFamily IPv4 -ErrorAction Stop).ServerAddresses); $lista+=[pscustomobject]@{guid=$g;indice=[int]$a.ifIndex;nome=[string]$a.Name;descricao=[string]$a.InterfaceDescription;manual=[bool]$ns;servidores=$s} }; $j=ConvertTo-Json -InputObject $lista -Compress -Depth 3; [regex]::Replace($j,'[^\x00-\x7F]',{param($m) ('\u{0:x4}' -f [int][char]$m.Value)})"#;

// PREMISSA: o PowerShell do Windows fica em %SystemRoot%\System32\WindowsPowerShell\v1.0 (caminho
// completo: não depende do PATH)
fn caminho_powershell() -> String {
    let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    format!("{raiz}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")
}

fn rodar(script: &str) -> Result<std::process::Output, String> {
    std::process::Command::new(caminho_powershell())
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Não foi possível abrir o PowerShell: {e}"))
}

fn rodar_texto(script: &str) -> Result<String, String> {
    let saida = rodar(script)?;
    if !saida.status.success() {
        let erro = String::from_utf8_lossy(&saida.stderr).trim().to_string();
        return Err(if erro.is_empty() { format!("o PowerShell terminou com o código {:?}", saida.status.code()) } else { erro });
    }
    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}

pub struct LeitorWindows;

impl LeitorDns for LeitorWindows {
    fn adaptadores(&self) -> Result<Vec<Adaptador>, String> {
        interpretar_leitura(&rodar_texto(SCRIPT_LEITURA)?)
    }
}

/// Só o processo elevado usa
pub struct AplicadorWindows;

impl AplicadorDns for AplicadorWindows {
    fn definir(&self, indice: u32, config: &ConfigDns) -> Result<(), String> {
        rodar_texto(&script_definir(indice, config)).map(|_| ())
    }
}

/// Reabre o próprio programa pelo PowerShell com `Start-Process -Verb RunAs` e espera terminar (na troca,
/// até o fim da contagem de 60 s)
pub struct ElevadorDnsPowerShell;

impl ElevadorDns for ElevadorDnsPowerShell {
    fn executar(&self, pedido: &PedidoDns) -> ResultadoElevacao {
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => return ResultadoElevacao::NaoIniciou(format!("Não foi possível achar o programa: {e}")),
        };
        let script = match montar_script_de(MARCA_DNS, &exe.to_string_lossy(), &pedido.argumentos(), argumento_seguro) {
            Ok(s) => s,
            Err(e) => return ResultadoElevacao::NaoIniciou(e),
        };
        match rodar(&script) {
            // 223 = o usuário cancelou o UAC (mesmo contrato da RN24b); 0 = o processo elevado rodou até o fim
            Ok(s) => match s.status.code() {
                Some(223) => ResultadoElevacao::Negado,
                Some(0) => ResultadoElevacao::Executado { erro: None },
                Some(c) => ResultadoElevacao::NaoIniciou(format!("O PowerShell terminou com o código {c}.")),
                None => ResultadoElevacao::NaoIniciou("O PowerShell foi encerrado antes de terminar.".into()),
            },
            Err(e) => ResultadoElevacao::NaoIniciou(e),
        }
    }
}
