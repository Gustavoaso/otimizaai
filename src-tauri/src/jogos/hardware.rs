//! Leitura do computador para o "Vai rodar?": só leitura, sem rede e sem processo externo.
//! CPU, RAM, disco e SO vêm do `sysinfo`; a GPU, no Windows, do WMI (D-048), no macOS do IOKit
//! (já usado na coleta). A escolha e a limpeza dos dados são puras e testadas; só `ler_gpu` e a
//! consulta ao WMI dependem do sistema.

// Fora do Windows e do macOS não há leitura de GPU: a escolha fica só para os testes
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use super::comparar::{Hardware, LeituraDisco, LeituraGpu, SoLido, TipoDisco};
use super::niveis;
use sysinfo::{DiskKind, Disks, System};

/// Uma controladora de vídeo como o sistema a descreve
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacaLida {
    pub nome: String,
    pub vram_mb: Option<u64>,
    /// `vram_mb` veio do `AdapterRAM` (32 bits) e pode estar cortado em 4095 MB
    pub vram_truncada: bool,
}

/// `AdapterRAM` (uint32 do WMI) satura em 4095 MB (4293918720 bytes) em placas de 4 GB ou mais
const TETO_ADAPTER_RAM_MB: u64 = 4095;

/// Bytes do valor `HardwareInformation.qwMemorySize` do registro: REG_QWORD (8 bytes) ou
/// REG_BINARY com 8 (ou 4) bytes, em little endian. Outro tamanho não é confiável
pub fn bytes_para_u64(valor: &[u8]) -> Option<u64> {
    match valor.len() {
        8 => Some(u64::from_le_bytes(valor.try_into().ok()?)),
        4 => Some(u64::from(u32::from_le_bytes(valor.try_into().ok()?))),
        _ => None,
    }
}

/// VRAM dedicada de uma placa em MB e se o valor pode estar truncado. A fonte de 64 bits do
/// registro (`registro`: descrição do driver e `qwMemorySize` em bytes) vence quando o nome da
/// placa bate; sem ela, vale o `AdapterRAM`, marcado como truncado a partir de 4095 MB
pub fn vram_da_placa(nome: &str, registro: &[(String, u64)], adapter_ram_bytes: Option<u64>) -> (Option<u64>, bool) {
    const MB: u64 = 1024 * 1024;
    let nome = nome.trim().to_lowercase();
    let do_registro = registro
        .iter()
        .find(|(desc, bytes)| *bytes > 0 && desc.trim().to_lowercase() == nome)
        .map(|(_, bytes)| bytes / MB);
    if let Some(mb) = do_registro {
        return (Some(mb), false);
    }
    match adapter_ram_bytes.map(|b| b / MB) {
        Some(mb) => (Some(mb), mb >= TETO_ADAPTER_RAM_MB),
        None => (None, false),
    }
}

/// Adaptadores que não são a placa do usuário (tela remota, driver básico, monitor virtual)
const NAO_E_PLACA: &[&str] = &["microsoft basic", "microsoft remote", "remote display", "virtual", "parsec", "meta virtual"];

/// A placa que vale quando há mais de uma (integrada + dedicada): a de maior nível na tabela;
/// sem nenhuma na tabela, a primeira. Nenhuma sobrando: sem GPU detectada
pub fn escolher_gpu(placas: Vec<PlacaLida>) -> LeituraGpu {
    let reais: Vec<PlacaLida> = placas
        .into_iter()
        .filter(|p| {
            let n = niveis::normalizar(&p.nome);
            !n.is_empty() && !NAO_E_PLACA.iter().any(|x| n.contains(x))
        })
        .collect();
    let nivel = |p: &PlacaLida| niveis::achar_placa(&p.nome).map_or(0, |t| t.nivel);
    // max_by_key devolve o último empate: o reverso mantém a primeira da lista
    let Some(escolhida) = reais.iter().rev().max_by_key(|p| nivel(p)).cloned() else {
        return LeituraGpu::Nenhuma;
    };
    LeituraGpu::Placa { nome: escolhida.nome, vram_mb: escolhida.vram_mb, vram_truncada: escolhida.vram_truncada }
}

/// Identifica o sistema pelos textos do `sysinfo`. No Windows, `long_os_version` é "Windows 11 Pro"
/// e `os_version` é "11 (22631)"
pub fn so_pelo_sistema(nome: Option<&str>, versao_longa: Option<&str>, versao: Option<&str>) -> SoLido {
    let nome_normalizado = nome.map(str::to_lowercase).unwrap_or_default();
    if !nome_normalizado.contains("windows") {
        return SoLido::Outro(match nome_normalizado.as_str() {
            "darwin" | "macos" => "macOS".to_string(),
            "" => "Sistema desconhecido".to_string(),
            _ => nome.unwrap_or_default().to_string(),
        });
    }
    let longa = versao_longa.unwrap_or_default().to_lowercase();
    let principal = versao.unwrap_or_default().split([' ', '.']).next().unwrap_or_default();
    if longa.contains("windows 11") || principal == "11" {
        SoLido::Windows11
    } else if longa.contains("windows 10") || principal == "10" {
        SoLido::Windows10
    } else {
        SoLido::WindowsOutro
    }
}

/// Um volume como o sistema o descreve
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volume {
    pub total_gb: u64,
    pub livre_gb: u64,
    pub removivel: bool,
    pub tipo: TipoDisco,
}

/// O volume interno com mais espaço livre: é onde o usuário tem mais chance de instalar.
/// PREMISSA: o app não sabe em que unidade o jogo será instalado; usa a de mais espaço livre
pub fn escolher_disco(volumes: &[Volume]) -> Option<LeituraDisco> {
    volumes
        .iter()
        .filter(|v| v.total_gb > 0 && !v.removivel)
        .max_by_key(|v| v.livre_gb)
        .map(|v| LeituraDisco { livre_gb: v.livre_gb, tipo: v.tipo })
}

/// VRAM de 64 bits que o driver grava no registro, por placa (HKLM, só leitura, sem administrador)
#[cfg(windows)]
fn vram_do_registro() -> Vec<(String, u64)> {
    use windows_registry::LOCAL_MACHINE;
    const CLASSE_VIDEO: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11cd-bfc1-08002be10318}";
    let Ok(classe) = LOCAL_MACHINE.open(CLASSE_VIDEO) else { return Vec::new() };
    let Ok(subchaves) = classe.keys() else { return Vec::new() };
    subchaves
        .filter_map(|nome| {
            let chave = classe.open(&nome).ok()?;
            let descricao = chave.get_string("DriverDesc").ok()?;
            let valor = chave.get_value("HardwareInformation.qwMemorySize").ok()?;
            let bytes: &[u8] = &valor;
            Some((descricao, bytes_para_u64(bytes)?))
        })
        .collect()
}

#[cfg(windows)]
fn ler_gpu() -> (LeituraGpu, Option<String>) {
    use serde::Deserialize;
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Controladora {
        name: Option<String>,
        // uint32 no WMI: trava em 4 GB; a VRAM real vem do registro (`vram_da_placa`)
        #[serde(rename = "AdapterRAM")]
        adapter_ram: Option<u64>,
    }
    let lida: Result<Vec<Controladora>, String> = wmi::WMIConnection::new()
        .and_then(|con| con.raw_query("SELECT Name, AdapterRAM FROM Win32_VideoController"))
        .map_err(|e| e.to_string());
    match lida {
        Ok(lista) => {
            let registro = vram_do_registro();
            let placas = lista
                .into_iter()
                .filter_map(|c| {
                    let nome = c.name?;
                    let (vram_mb, vram_truncada) = vram_da_placa(&nome, &registro, c.adapter_ram);
                    Some(PlacaLida { nome, vram_mb, vram_truncada })
                })
                .collect();
            (escolher_gpu(placas), None)
        }
        Err(e) => (LeituraGpu::Erro, Some(format!("A leitura da placa de vídeo falhou ({e})."))),
    }
}

#[cfg(target_os = "macos")]
fn ler_gpu() -> (LeituraGpu, Option<String>) {
    let nome = crate::coleta::gpu_macos::ler().nome;
    let placas = nome.map(|nome| PlacaLida { nome, vram_mb: None, vram_truncada: false }).into_iter().collect();
    (escolher_gpu(placas), None)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn ler_gpu() -> (LeituraGpu, Option<String>) {
    // Sem leitura de GPU fora do Windows e do macOS: "sem GPU detectada", e o usuário pode escolher
    (LeituraGpu::Nenhuma, None)
}

/// Lê o computador agora. Pode demorar (WMI): quem chama roda fora da thread da interface
pub fn ler() -> Hardware {
    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();

    let cpu = sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty());
    let ram_mb = Some(sys.total_memory() / (1024 * 1024)).filter(|mb| *mb > 0);

    let discos = Disks::new_with_refreshed_list();
    const GIB: u64 = 1024 * 1024 * 1024;
    let volumes: Vec<Volume> = discos
        .iter()
        .map(|d| {
            let tipo = match d.kind() {
                DiskKind::SSD => TipoDisco::Ssd,
                DiskKind::HDD => TipoDisco::Hdd,
                _ => TipoDisco::Desconhecido,
            };
            Volume { total_gb: d.total_space() / GIB, livre_gb: d.available_space() / GIB, removivel: d.is_removable(), tipo }
        })
        .collect();

    let (gpu, detalhe_erro) = ler_gpu();
    Hardware {
        cpu,
        gpu,
        ram_mb,
        disco: escolher_disco(&volumes),
        so: Some(so_pelo_sistema(System::name().as_deref(), System::long_os_version().as_deref(), System::os_version().as_deref())),
        detalhe_erro,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placa(nome: &str, vram_mb: Option<u64>) -> PlacaLida {
        PlacaLida { nome: nome.into(), vram_mb, vram_truncada: vram_mb == Some(4095) }
    }

    const MB: u64 = 1024 * 1024;

    fn registro(nome: &str, mb: u64) -> (String, u64) {
        (nome.to_string(), mb * MB)
    }

    #[test]
    fn vram_de_64_bits_do_registro_vale_mais_que_o_adapter_ram() {
        // RTX 4070 de 12 GB: o AdapterRAM satura em 4293918720 bytes, o registro tem o valor inteiro
        let reg = [registro("Intel(R) UHD Graphics 630", 128), registro("NVIDIA GeForce RTX 4070", 12288)];
        let (mb, truncada) = vram_da_placa("NVIDIA GeForce RTX 4070", &reg, Some(4_293_918_720));
        assert_eq!((mb, truncada), (Some(12288), false));
    }

    #[test]
    fn nome_compara_sem_diferenciar_maiuscula_nem_espaco_nas_pontas() {
        let reg = [registro("NVIDIA GeForce RTX 4070 ", 12288)];
        assert_eq!(vram_da_placa(" nvidia geforce rtx 4070", &reg, None), (Some(12288), false));
    }

    #[test]
    fn sem_registro_o_adapter_ram_no_teto_e_marcado_como_truncado() {
        assert_eq!(vram_da_placa("GPU X", &[], Some(4_293_918_720)), (Some(4095), true));
        // Placa pequena: o AdapterRAM é a capacidade de verdade
        assert_eq!(vram_da_placa("GPU Y", &[], Some(2048 * MB)), (Some(2048), false));
        assert_eq!(vram_da_placa("GPU Z", &[], None), (None, false));
    }

    #[test]
    fn registro_de_outra_placa_ou_zerado_nao_serve() {
        let reg = [registro("Outra Placa", 8192), registro("GPU X", 0)];
        assert_eq!(vram_da_placa("GPU X", &reg, Some(1024 * MB)), (Some(1024), false));
    }

    #[test]
    fn valor_do_registro_em_8_ou_4_bytes_e_o_resto_e_recusado() {
        assert_eq!(bytes_para_u64(&(12288 * MB).to_le_bytes()), Some(12288 * MB));
        assert_eq!(bytes_para_u64(&(2048u32 * 1024 * 1024).to_le_bytes()), Some(2048 * MB));
        assert_eq!(bytes_para_u64(&[]), None);
        assert_eq!(bytes_para_u64(&[1, 2, 3]), None);
    }

    #[test]
    fn com_integrada_e_dedicada_vale_a_de_maior_nivel() {
        let lida = escolher_gpu(vec![placa("Intel(R) UHD Graphics 630", Some(1024)), placa("NVIDIA GeForce RTX 3060", Some(4095))]);
        assert_eq!(lida, LeituraGpu::Placa { nome: "NVIDIA GeForce RTX 3060".into(), vram_mb: Some(4095), vram_truncada: true });
    }

    #[test]
    fn ignora_adaptador_virtual_e_sem_nada_diz_nenhuma() {
        let lida = escolher_gpu(vec![placa("Microsoft Basic Display Adapter", None), placa("Parsec Virtual Display Adapter", None), placa("", None)]);
        assert_eq!(lida, LeituraGpu::Nenhuma);
        assert_eq!(escolher_gpu(vec![]), LeituraGpu::Nenhuma);
    }

    #[test]
    fn fora_da_tabela_fica_com_a_primeira() {
        let lida = escolher_gpu(vec![placa("NVIDIA GeForce RTX 5070 Ti", Some(4095)), placa("Placa Desconhecida", None)]);
        assert_eq!(lida, LeituraGpu::Placa { nome: "NVIDIA GeForce RTX 5070 Ti".into(), vram_mb: Some(4095), vram_truncada: true });
        // A da tabela vence a desconhecida mesmo vindo depois
        let lida = escolher_gpu(vec![placa("Placa Desconhecida", None), placa("AMD Radeon RX 580 Series", Some(4095))]);
        assert!(matches!(lida, LeituraGpu::Placa { nome, .. } if nome.contains("RX 580")));
    }

    #[test]
    fn so_do_windows_pelos_textos_do_sysinfo() {
        assert_eq!(so_pelo_sistema(Some("Windows"), Some("Windows 11 Pro"), Some("11 (22631)")), SoLido::Windows11);
        assert_eq!(so_pelo_sistema(Some("Windows"), Some("Windows 10 Pro"), Some("10 (19045)")), SoLido::Windows10);
        // Só um dos textos disponível
        assert_eq!(so_pelo_sistema(Some("Windows"), None, Some("11 (22000)")), SoLido::Windows11);
        assert_eq!(so_pelo_sistema(Some("Windows"), Some("Windows 10 Home"), None), SoLido::Windows10);
        assert_eq!(so_pelo_sistema(Some("Windows"), None, None), SoLido::WindowsOutro);
        assert_eq!(so_pelo_sistema(Some("Windows"), Some("Windows 8.1"), Some("6 (9600)")), SoLido::WindowsOutro);
    }

    #[test]
    fn so_que_nao_e_windows() {
        assert_eq!(so_pelo_sistema(Some("Darwin"), Some("macOS 14.5"), Some("14.5")), SoLido::Outro("macOS".into()));
        assert_eq!(so_pelo_sistema(Some("Ubuntu"), None, None), SoLido::Outro("Ubuntu".into()));
        assert_eq!(so_pelo_sistema(None, None, None), SoLido::Outro("Sistema desconhecido".into()));
    }

    #[test]
    fn disco_vale_o_interno_com_mais_espaco() {
        let v = |total_gb, livre_gb, removivel, tipo| Volume { total_gb, livre_gb, removivel, tipo };
        let lido = escolher_disco(&[
            v(500, 100, false, TipoDisco::Ssd),
            v(2000, 900, true, TipoDisco::Hdd), // pendrive/externo não conta
            v(1000, 400, false, TipoDisco::Hdd),
            v(0, 0, false, TipoDisco::Desconhecido), // volume vazio não conta
        ]);
        assert_eq!(lido, Some(LeituraDisco { livre_gb: 400, tipo: TipoDisco::Hdd }));
        assert_eq!(escolher_disco(&[]), None);
        assert_eq!(escolher_disco(&[v(64, 10, true, TipoDisco::Ssd)]), None);
    }

    #[test]
    fn leitura_real_volta_sem_quebrar() {
        // Não assume a máquina (CI e contêiner podem não informar CPU): o SO sempre vem
        assert!(ler().so.is_some());
    }
}
