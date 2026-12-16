//! Regras puras do DNS (RN24c.2, RN07): a lista fechada de servidores, o valor de um adaptador, a
//! leitura vinda do PowerShell e o pedido que atravessa a linha de comando do processo elevado.
//! Nada aqui toca o sistema; roda em qualquer sistema operacional.

// Leitura e linha de comando só são usadas no Windows; nos outros sistemas as peças ficam só nos testes
#![cfg_attr(not(windows), allow(dead_code))]

use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

/// RN07: a troca volta sozinha em 60 s se o usuário não clicar em "Manter"
pub const SEGUNDOS_CONTAGEM: u64 = 60;

/// Primeiro argumento que faz o programa se comportar como o processo elevado do DNS
pub const MARCA_DNS: &str = "--dns-elevado";

// PREMISSA: o app só mexe no DNS de IPv4; um valor manual com mais de 4 endereços ou com outra coisa
// que não IPv4 não pode ser guardado para o Desfazer, então o adaptador fica sem botão de aplicar.
const MAXIMO_MANUAL: usize = 4;

const CLOUDFLARE: [Ipv4Addr; 2] = [Ipv4Addr::new(1, 1, 1, 1), Ipv4Addr::new(1, 0, 0, 1)];
const GOOGLE: [Ipv4Addr; 2] = [Ipv4Addr::new(8, 8, 8, 8), Ipv4Addr::new(8, 8, 4, 4)];

/// A lista fechada (RN24c.2): a tela só diz qual; os endereços moram aqui
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Servidor {
    Automatico,
    Cloudflare,
    Google,
}

impl Servidor {
    pub const TODOS: [Servidor; 3] = [Servidor::Automatico, Servidor::Cloudflare, Servidor::Google];

    pub fn texto(self) -> &'static str {
        match self {
            Servidor::Automatico => "automatico",
            Servidor::Cloudflare => "cloudflare",
            Servidor::Google => "google",
        }
    }

    pub fn de_texto(t: &str) -> Option<Servidor> {
        Servidor::TODOS.into_iter().find(|s| s.texto() == t)
    }

    pub fn nome(self) -> &'static str {
        match self {
            Servidor::Automatico => "Automático",
            Servidor::Cloudflare => "Cloudflare",
            Servidor::Google => "Google",
        }
    }

    pub fn enderecos(self) -> &'static [Ipv4Addr] {
        match self {
            Servidor::Automatico => &[],
            Servidor::Cloudflare => &CLOUDFLARE,
            Servidor::Google => &GOOGLE,
        }
    }

    pub fn config(self) -> ConfigDns {
        match self {
            Servidor::Automatico => ConfigDns::Automatico,
            outro => ConfigDns::Manual(outro.enderecos().to_vec()),
        }
    }
}

fn juntar(enderecos: &[Ipv4Addr], separador: &str) -> String {
    enderecos.iter().map(|e| e.to_string()).collect::<Vec<_>>().join(separador)
}

/// O que um adaptador usa: o que o roteador entrega (DHCP) ou endereços digitados
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigDns {
    Automatico,
    Manual(Vec<Ipv4Addr>),
}

impl ConfigDns {
    /// A opção da lista fechada que corresponde a este valor; `None` = manual de outra origem
    pub fn servidor(&self) -> Option<Servidor> {
        Servidor::TODOS.into_iter().find(|s| s.config() == *self)
    }

    /// Texto da tela: "Automático (DHCP)", "Cloudflare 1.1.1.1 · 1.0.0.1" ou "manual 192.168.0.1"
    pub fn rotulo(&self) -> String {
        match (self, self.servidor()) {
            (ConfigDns::Automatico, _) => "Automático (DHCP)".to_string(),
            (ConfigDns::Manual(e), Some(s)) => format!("{} {}", s.nome(), juntar(e, " · ")),
            (ConfigDns::Manual(e), None) => format!("manual {}", juntar(e, " · ")),
        }
    }

    /// Como atravessa a linha de comando: `auto` ou os endereços separados por vírgula
    pub fn argumento(&self) -> String {
        match self {
            ConfigDns::Automatico => "auto".to_string(),
            ConfigDns::Manual(e) => juntar(e, ","),
        }
    }

    /// Só IPv4 em pontos (até 4); qualquer outra coisa é recusada
    pub fn de_argumento(t: &str) -> Result<ConfigDns, String> {
        if t == "auto" {
            return Ok(ConfigDns::Automatico);
        }
        let enderecos = t
            .split(',')
            .map(|p| p.parse::<Ipv4Addr>().map_err(|_| "Endereço de DNS inválido.".to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        if enderecos.is_empty() || enderecos.len() > MAXIMO_MANUAL {
            return Err("Quantidade de endereços de DNS inválida.".into());
        }
        Ok(ConfigDns::Manual(enderecos))
    }
}

/// Um adaptador físico conectado, com o DNS lido agora
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adaptador {
    /// GUID do Windows em minúsculas e sem chaves: é o id estável que a tela devolve
    pub guid: String,
    /// Índice do Windows (muda entre reinícios; só vale dentro do mesmo processo)
    pub indice: u32,
    pub nome: String,
    pub descricao: String,
    /// `Err` = o valor manual não cabe na regra (não dá para guardar para o Desfazer)
    pub atual: Result<ConfigDns, String>,
}

/// 8-4-4-4-12 dígitos hexadecimais minúsculos
pub fn guid_valido(g: &str) -> bool {
    let partes: Vec<&str> = g.split('-').collect();
    partes.len() == 5
        && partes.iter().zip([8, 4, 4, 4, 12]).all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Servidores {
    Um(String),
    Varios(Vec<String>),
}

#[derive(Deserialize)]
struct Linha {
    guid: String,
    indice: u32,
    nome: String,
    descricao: Option<String>,
    manual: bool,
    #[serde(default)]
    servidores: Option<Servidores>,
}

fn config_da_linha(l: &Linha) -> Result<ConfigDns, String> {
    if !l.manual {
        return Ok(ConfigDns::Automatico);
    }
    let textos: Vec<String> = match &l.servidores {
        Some(Servidores::Um(s)) => vec![s.clone()],
        Some(Servidores::Varios(v)) => v.clone(),
        None => vec![],
    };
    let enderecos = textos
        .iter()
        .map(|t| t.trim().parse::<Ipv4Addr>().map_err(|_| format!("endereço de DNS que o app não guarda: {t}")))
        .collect::<Result<Vec<_>, _>>()?;
    if enderecos.is_empty() || enderecos.len() > MAXIMO_MANUAL {
        return Err("o DNS manual não tem de 1 a 4 endereços IPv4".into());
    }
    Ok(ConfigDns::Manual(enderecos))
}

/// Entende o JSON que o PowerShell devolve. Linha com GUID fora do formato é descartada: sem id
/// seguro o adaptador não pode ser endereçado
pub fn interpretar_leitura(json: &str) -> Result<Vec<Adaptador>, String> {
    let json = json.trim().trim_start_matches('\u{feff}');
    if json.is_empty() {
        return Err("a leitura voltou vazia".into());
    }
    let valor: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("leitura ilegível: {e}"))?;
    // PREMISSA: o PowerShell 5.1 pode entregar um objeto solto quando há um só adaptador
    let valor = if valor.is_object() { serde_json::Value::Array(vec![valor]) } else { valor };
    let linhas: Vec<Linha> = serde_json::from_value(valor).map_err(|e| format!("leitura ilegível: {e}"))?;
    Ok(linhas
        .into_iter()
        .filter_map(|l| {
            let guid = l.guid.trim().trim_matches(|c| c == '{' || c == '}').to_lowercase();
            guid_valido(&guid).then(|| Adaptador {
                atual: config_da_linha(&l),
                guid,
                indice: l.indice,
                nome: l.nome,
                descricao: l.descricao.unwrap_or_default(),
            })
        })
        .collect())
}

/// Comando do Windows que grava o DNS de um adaptador. Só entram o índice (número) e endereços
/// `Ipv4Addr` (dígitos e pontos): nada que a tela digitou
pub fn script_definir(indice: u32, config: &ConfigDns) -> String {
    match config {
        ConfigDns::Automatico => format!("Set-DnsClientServerAddress -InterfaceIndex {indice} -ResetServerAddresses -ErrorAction Stop"),
        ConfigDns::Manual(e) => {
            let lista = e.iter().map(|a| format!("'{a}'")).collect::<Vec<_>>().join(",");
            format!("Set-DnsClientServerAddress -InterfaceIndex {indice} -ServerAddresses ({lista}) -ErrorAction Stop")
        }
    }
}

// ---- Pedido ao processo elevado ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcaoDns {
    Aplicar,
    Desfazer,
}

impl AcaoDns {
    pub fn texto(self) -> &'static str {
        match self {
            AcaoDns::Aplicar => "aplicar",
            AcaoDns::Desfazer => "desfazer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoDns {
    pub acao: AcaoDns,
    pub guid: String,
    /// Só no Aplicar
    pub novo: Option<Servidor>,
    /// Aplicar: o valor a devolver se não houver "Manter". Desfazer: o valor a restaurar
    pub anterior: ConfigDns,
    /// Id da sessão (32 hexadecimais); dá o nome dos arquivos de estado e sinal
    pub id: String,
}

fn conferir_ids(guid: &str, id: &str) -> Result<(), String> {
    if !guid_valido(guid) {
        return Err("Identificador de adaptador inválido.".into());
    }
    if !crate::otimizacoes::avancado::elevacao::id_valido(id) {
        return Err("Identificador de sessão inválido.".into());
    }
    Ok(())
}

impl PedidoDns {
    pub fn aplicar(guid: &str, novo: Servidor, anterior: ConfigDns, id: &str) -> Result<Self, String> {
        conferir_ids(guid, id)?;
        if novo.config() == anterior {
            return Err("O adaptador já usa esse servidor.".into());
        }
        Ok(PedidoDns { acao: AcaoDns::Aplicar, guid: guid.into(), novo: Some(novo), anterior, id: id.into() })
    }

    pub fn desfazer(guid: &str, anterior: ConfigDns, id: &str) -> Result<Self, String> {
        conferir_ids(guid, id)?;
        Ok(PedidoDns { acao: AcaoDns::Desfazer, guid: guid.into(), novo: None, anterior, id: id.into() })
    }

    /// `--dns-elevado <acao> <guid> <novo|-> <anterior> <id>`
    pub fn argumentos(&self) -> Vec<String> {
        vec![
            MARCA_DNS.into(),
            self.acao.texto().into(),
            self.guid.clone(),
            self.novo.map_or("-".to_string(), |s| s.texto().to_string()),
            self.anterior.argumento(),
            self.id.clone(),
        ]
    }

    /// Lê e valida os 5 argumentos depois da marca; qualquer coisa fora do formato é recusada
    pub fn de_argumentos(args: &[String]) -> Result<Self, String> {
        let [acao, guid, novo, anterior, id] = args else { return Err("Quantidade de argumentos inválida.".into()) };
        let anterior = ConfigDns::de_argumento(anterior)?;
        match acao.as_str() {
            "aplicar" => PedidoDns::aplicar(guid, Servidor::de_texto(novo).ok_or("Servidor fora da lista.")?, anterior, id),
            "desfazer" if novo == "-" => PedidoDns::desfazer(guid, anterior, id),
            _ => Err("Ação desconhecida.".into()),
        }
    }
}

/// Só estes caracteres atravessam para o PowerShell: minúsculas, dígitos, `-`, `.` e `,`
pub fn argumento_seguro(a: &str) -> bool {
    !a.is_empty() && a.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.' | b','))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUID: &str = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";
    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn ip(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
        Ipv4Addr::new(a, b, c, d)
    }

    #[test]
    fn lista_fechada_tem_so_tres_opcoes_com_enderecos_fixos() {
        assert_eq!(Servidor::TODOS.len(), 3);
        assert_eq!(Servidor::Automatico.config(), ConfigDns::Automatico);
        assert_eq!(Servidor::Cloudflare.config(), ConfigDns::Manual(vec![ip(1, 1, 1, 1), ip(1, 0, 0, 1)]));
        assert_eq!(Servidor::Google.config(), ConfigDns::Manual(vec![ip(8, 8, 8, 8), ip(8, 8, 4, 4)]));
        for s in Servidor::TODOS {
            assert_eq!(Servidor::de_texto(s.texto()), Some(s));
            assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{}\"", s.texto()));
        }
        for ruim in ["", "quad9", "Cloudflare", "1.1.1.1", "cloudflare ", "automatico\n"] {
            assert_eq!(Servidor::de_texto(ruim), None, "{ruim:?}");
        }
    }

    #[test]
    fn rotulos_dizem_o_que_o_adaptador_usa() {
        assert_eq!(ConfigDns::Automatico.rotulo(), "Automático (DHCP)");
        assert_eq!(Servidor::Cloudflare.config().rotulo(), "Cloudflare 1.1.1.1 · 1.0.0.1");
        assert_eq!(ConfigDns::Manual(vec![ip(192, 168, 0, 1)]).rotulo(), "manual 192.168.0.1");
        assert_eq!(ConfigDns::Manual(vec![ip(1, 1, 1, 1)]).servidor(), None, "só um dos dois não é Cloudflare");
        assert_eq!(Servidor::Google.config().servidor(), Some(Servidor::Google));
        assert_eq!(ConfigDns::Manual(vec![ip(192, 168, 0, 1)]).servidor(), None);
    }

    #[test]
    fn argumento_de_config_ida_e_volta_e_recusa_o_resto() {
        for c in [ConfigDns::Automatico, Servidor::Google.config(), ConfigDns::Manual(vec![ip(192, 168, 0, 1)])] {
            assert_eq!(ConfigDns::de_argumento(&c.argumento()), Ok(c));
        }
        for ruim in ["", "AUTO", "1.1.1", "1.1.1.1,", ",1.1.1.1", "01.1.1.1", "1.1.1.1;calc", "::1", "1.1.1.1 8.8.8.8", "a,b", "1.1.1.1,1.1.1.2,1.1.1.3,1.1.1.4,1.1.1.5", "$(x)", "-1.1.1.1"] {
            assert!(ConfigDns::de_argumento(ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn json_da_config_para_o_registro_ida_e_volta() {
        let c = ConfigDns::Manual(vec![ip(192, 168, 0, 1)]);
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<ConfigDns>(&json).unwrap(), c);
        assert_eq!(serde_json::from_str::<ConfigDns>("\"automatico\"").unwrap(), ConfigDns::Automatico);
    }

    #[test]
    fn guid_so_no_formato_exato() {
        assert!(guid_valido(GUID));
        for ruim in ["", "{0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0}", "0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0", "0f1e2d3c4b5a69788796a5b4c3d2e1f0", "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f", "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1fg", "; calc"] {
            assert!(!guid_valido(ruim), "{ruim:?}");
        }
    }

    #[test]
    fn leitura_do_powershell_vira_adaptadores() {
        let json = r#"[
          {"guid":"{0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0}","indice":12,"nome":"Wi-Fi","descricao":"Intel Wi-Fi 6E AX211","manual":false,"servidores":["192.168.0.1"]},
          {"guid":"11111111-2222-3333-4444-555555555555","indice":5,"nome":"Ethernet","descricao":"Realtek PCIe GbE","manual":true,"servidores":"192.168.0.1"},
          {"guid":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","indice":7,"nome":"Outro","descricao":null,"manual":true,"servidores":["2001:4860:4860::8888"]}
        ]"#;
        let a = interpretar_leitura(json).unwrap();
        assert_eq!(a.len(), 3);
        assert_eq!(a[0].guid, GUID);
        assert_eq!(a[0].indice, 12);
        assert_eq!(a[0].atual, Ok(ConfigDns::Automatico), "DHCP: os endereços entregues não contam");
        assert_eq!(a[1].atual, Ok(ConfigDns::Manual(vec![ip(192, 168, 0, 1)])));
        assert!(a[2].atual.is_err(), "IPv6 manual não cabe no que o app guarda");
        assert_eq!(a[2].descricao, "");
    }

    #[test]
    fn leitura_recusa_vazio_lixo_e_descarta_guid_ruim() {
        assert!(interpretar_leitura("").is_err());
        assert!(interpretar_leitura("   \n").is_err());
        assert!(interpretar_leitura("não é json").is_err());
        assert!(interpretar_leitura("{}").is_err());
        let json = r#"[{"guid":"x; calc","indice":1,"nome":"N","descricao":"D","manual":false}]"#;
        assert_eq!(interpretar_leitura(json).unwrap(), vec![]);
        assert_eq!(interpretar_leitura("[]").unwrap(), vec![]);
        let com_bom = format!("\u{feff}[{{\"guid\":\"{GUID}\",\"indice\":1,\"nome\":\"N\",\"descricao\":\"D\",\"manual\":false}}]");
        assert_eq!(interpretar_leitura(&com_bom).unwrap().len(), 1);
    }

    #[test]
    fn manual_sem_endereco_ou_com_mais_de_quatro_nao_e_guardado() {
        let sem = r#"[{"guid":"0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0","indice":1,"nome":"N","descricao":"D","manual":true,"servidores":[]}]"#;
        assert!(interpretar_leitura(sem).unwrap()[0].atual.is_err());
        let nulo = r#"[{"guid":"0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0","indice":1,"nome":"N","descricao":"D","manual":true,"servidores":null}]"#;
        assert!(interpretar_leitura(nulo).unwrap()[0].atual.is_err());
        let cinco = r#"[{"guid":"0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0","indice":1,"nome":"N","descricao":"D","manual":true,"servidores":["1.1.1.1","1.1.1.2","1.1.1.3","1.1.1.4","1.1.1.5"]}]"#;
        assert!(interpretar_leitura(cinco).unwrap()[0].atual.is_err());
    }

    #[test]
    fn comando_de_definir_so_leva_indice_e_ipv4() {
        assert_eq!(script_definir(12, &ConfigDns::Automatico), "Set-DnsClientServerAddress -InterfaceIndex 12 -ResetServerAddresses -ErrorAction Stop");
        assert_eq!(
            script_definir(5, &Servidor::Cloudflare.config()),
            "Set-DnsClientServerAddress -InterfaceIndex 5 -ServerAddresses ('1.1.1.1','1.0.0.1') -ErrorAction Stop"
        );
    }

    #[test]
    fn pedido_ida_e_volta_pela_linha_de_comando() {
        let a = PedidoDns::aplicar(GUID, Servidor::Cloudflare, ConfigDns::Manual(vec![ip(192, 168, 0, 1)]), ID).unwrap();
        assert_eq!(a.argumentos(), vec!["--dns-elevado", "aplicar", GUID, "cloudflare", "192.168.0.1", ID]);
        assert_eq!(PedidoDns::de_argumentos(&a.argumentos()[1..]).unwrap(), a);
        let d = PedidoDns::desfazer(GUID, ConfigDns::Automatico, ID).unwrap();
        assert_eq!(d.argumentos(), vec!["--dns-elevado", "desfazer", GUID, "-", "auto", ID]);
        assert_eq!(PedidoDns::de_argumentos(&d.argumentos()[1..]).unwrap(), d);
        for p in [&a, &d] {
            assert!(p.argumentos()[1..].iter().all(|x| argumento_seguro(x)), "{:?}", p.argumentos());
        }
    }

    fn texto(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn pedido_fora_da_lista_fechada_e_recusado() {
        let ruins: Vec<Vec<&str>> = vec![
            vec![],
            vec!["aplicar", GUID, "cloudflare", "auto"],
            vec!["aplicar", GUID, "quad9", "auto", ID],
            vec!["aplicar", GUID, "1.1.1.1", "auto", ID],
            vec!["aplicar", GUID, "-", "auto", ID],
            vec!["aplicar", GUID, "automatico", "auto", ID],
            vec!["desfazer", GUID, "cloudflare", "auto", ID],
            vec!["apagar", GUID, "-", "auto", ID],
            vec!["aplicar", "{0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0}", "google", "auto", ID],
            vec!["aplicar", GUID, "google", "auto", "curto"],
            vec!["aplicar", GUID, "google", "8.8.8.8;calc", ID],
            vec!["aplicar", GUID, "google", "::1", ID],
            vec!["aplicar", GUID, "google", "google", ID],
        ];
        for r in ruins {
            assert!(PedidoDns::de_argumentos(&texto(&r)).is_err(), "{r:?}");
        }
        // Já usa o servidor pedido: sem mudança, recusado
        assert!(PedidoDns::aplicar(GUID, Servidor::Google, Servidor::Google.config(), ID).is_err());
        assert!(PedidoDns::aplicar(GUID, Servidor::Automatico, ConfigDns::Automatico, ID).is_err());
    }

    #[test]
    fn caracteres_seguros_recusam_o_que_o_powershell_interpretaria() {
        for ok in ["aplicar", "1.1.1.1,8.8.8.8", GUID, "-"] {
            assert!(argumento_seguro(ok), "{ok:?}");
        }
        for ruim in ["", "A", "a b", "a;b", "a'b", "a$b", "a`b", "a\nb", "a&b", "a|b", "a(b", "a\"b", "é"] {
            assert!(!argumento_seguro(ruim), "{ruim:?}");
        }
    }
}
