//! Regra pura dos drivers: classificação, links oficiais de lista fechada, data e seleção da lista.

use serde::Serialize;

/// Quantos drivers a tela recebe, no máximo; o Windows costuma listar centenas
const LIMITE_LISTA: usize = 200;

/// Uma linha do `Win32_PnPSignedDriver` como veio, sem tratamento
#[derive(Debug, Clone, Default)]
pub struct DriverBruto {
    pub nome: Option<String>,
    pub fabricante: Option<String>,
    pub versao: Option<String>,
    /// Data CIM ("20261021000000.000000+000")
    pub data: Option<String>,
    pub assinado: Option<bool>,
    /// `DeviceClass` do Windows ("DISPLAY", "NET", "MEDIA", ...)
    pub classe: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Categoria {
    Video,
    Rede,
    Audio,
    Outro,
}

/// Link da página oficial do fabricante. Sempre de `LINKS`, nunca montado a partir de texto lido
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkOficial {
    /// "Página oficial da NVIDIA"
    pub rotulo: String,
    /// Domínio que a tela mostra ao lado do texto
    pub dominio: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DriverVisivel {
    pub nome: String,
    pub fabricante: Option<String>,
    pub versao: String,
    /// AAAA-MM-DD; a tela formata
    pub data: String,
    /// `None` quando o Windows não informou
    pub assinado: Option<bool>,
    pub categoria: Categoria,
    /// Só em placa de vídeo, rede e áudio, e só de fabricante da lista fechada
    pub link: Option<LinkOficial>,
}

struct Fabricante {
    /// Termos (minúsculos, palavras inteiras) que, no nome do fabricante, apontam para ele
    termos: &'static [&'static str],
    nome: &'static str,
    dominio: &'static str,
    // PREMISSA: as páginas de download abaixo existem como estão; conferir antes de publicar.
    url: &'static str,
}

/// Lista fechada (RN10): só fabricantes de placa de vídeo, rede e áudio, só HTTPS
const LINKS: &[Fabricante] = &[
    Fabricante { termos: &["nvidia"], nome: "NVIDIA", dominio: "nvidia.com", url: "https://www.nvidia.com/drivers" },
    Fabricante { termos: &["amd", "ati", "advanced micro devices"], nome: "AMD", dominio: "amd.com", url: "https://www.amd.com/en/support" },
    Fabricante {
        termos: &["intel"],
        nome: "Intel",
        dominio: "intel.com",
        url: "https://www.intel.com/content/www/us/en/download-center/home.html",
    },
    Fabricante { termos: &["realtek"], nome: "Realtek", dominio: "realtek.com", url: "https://www.realtek.com/Download" },
];

/// PREMISSA: `DeviceClass` do Win32_PnPSignedDriver usa DISPLAY, NET e MEDIA (áudio); conferir numa VM com Windows.
pub fn categoria(classe: Option<&str>) -> Categoria {
    match classe.map(|c| c.trim().to_ascii_uppercase()).as_deref() {
        Some("DISPLAY") => Categoria::Video,
        Some("NET") => Categoria::Rede,
        Some("MEDIA") => Categoria::Audio,
        _ => Categoria::Outro,
    }
}

fn palavras(texto: &str) -> Vec<String> {
    texto
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Link oficial do fabricante, só para vídeo, rede e áudio; fabricante fora da lista não tem link
pub fn link_oficial(categoria: Categoria, fabricante: Option<&str>) -> Option<LinkOficial> {
    if categoria == Categoria::Outro {
        return None;
    }
    // Com espaços nas pontas, " amd " só casa a palavra inteira (nunca dentro de outra)
    let texto = format!(" {} ", palavras(fabricante?).join(" "));
    let f = LINKS.iter().find(|f| f.termos.iter().any(|t| texto.contains(&format!(" {t} "))))?;
    Some(LinkOficial { rotulo: format!("Página oficial da {}", f.nome), dominio: f.dominio.to_string(), url: f.url.to_string() })
}

/// "20261021000000.000000+000" -> "2026-10-21". Data impossível ou fora do formato vira `None`
pub fn data_iso(cim: &str) -> Option<String> {
    let inicio = cim.trim().get(..8)?;
    if !inicio.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (ano, mes, dia): (u32, u32, u32) = (inicio[..4].parse().ok()?, inicio[4..6].parse().ok()?, inicio[6..].parse().ok()?);
    // Driver mais antigo que 1990 é data zerada ou lixo, não data de verdade
    if ano < 1990 || !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    Some(format!("{ano:04}-{mes:02}-{dia:02}"))
}

fn limpo(texto: Option<&String>) -> Option<String> {
    let t: String = texto?.trim().chars().take(120).collect();
    (!t.is_empty()).then_some(t)
}

fn da_microsoft(fabricante: Option<&str>) -> bool {
    fabricante.is_some_and(|f| palavras(f).iter().any(|p| p == "microsoft"))
}

/// Escolhe e ordena o que a tela mostra.
/// PREMISSA: vale listar placa de vídeo, rede e áudio (onde há link oficial) e qualquer driver não
/// assinado; o resto (centenas de drivers do sistema) é ruído. Driver da Microsoft só entra se não for
/// assinado. Sem nome, versão ou data legível, a linha não entra. Mesmo nome e versão aparecem uma vez.
pub fn selecionar(brutos: Vec<DriverBruto>) -> Vec<DriverVisivel> {
    let mut lista: Vec<DriverVisivel> = Vec::new();
    for b in brutos {
        let (Some(nome), Some(versao), Some(data)) = (limpo(b.nome.as_ref()), limpo(b.versao.as_ref()), b.data.as_deref().and_then(data_iso)) else {
            continue;
        };
        let fabricante = limpo(b.fabricante.as_ref());
        let cat = categoria(b.classe.as_deref());
        let nao_assinado = b.assinado == Some(false);
        let entra = if da_microsoft(fabricante.as_deref()) { nao_assinado } else { cat != Categoria::Outro || nao_assinado };
        if !entra || lista.iter().any(|d| d.nome == nome && d.versao == versao) {
            continue;
        }
        let link = link_oficial(cat, fabricante.as_deref());
        lista.push(DriverVisivel { nome, fabricante, versao, data, assinado: b.assinado, categoria: cat, link });
    }
    let ordem = |c: Categoria| match c {
        Categoria::Video => 0,
        Categoria::Rede => 1,
        Categoria::Audio => 2,
        Categoria::Outro => 3,
    };
    lista.sort_by(|a, b| ordem(a.categoria).cmp(&ordem(b.categoria)).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
    lista.truncate(LIMITE_LISTA);
    lista
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bruto(nome: &str, fab: &str, versao: &str, data: &str, assinado: Option<bool>, classe: &str) -> DriverBruto {
        DriverBruto {
            nome: Some(nome.into()),
            fabricante: Some(fab.into()),
            versao: Some(versao.into()),
            data: Some(data.into()),
            assinado,
            classe: Some(classe.into()),
        }
    }

    #[test]
    fn categoria_por_classe_do_windows() {
        assert_eq!(categoria(Some("DISPLAY")), Categoria::Video);
        assert_eq!(categoria(Some("net")), Categoria::Rede);
        assert_eq!(categoria(Some(" MEDIA ")), Categoria::Audio);
        assert_eq!(categoria(Some("SYSTEM")), Categoria::Outro);
        assert_eq!(categoria(Some("")), Categoria::Outro);
        assert_eq!(categoria(None), Categoria::Outro);
    }

    #[test]
    fn link_so_de_fabricante_da_lista_fechada() {
        let nvidia = link_oficial(Categoria::Video, Some("NVIDIA")).unwrap();
        assert_eq!(nvidia.rotulo, "Página oficial da NVIDIA");
        assert_eq!(nvidia.dominio, "nvidia.com");
        assert!(nvidia.url.starts_with("https://"));
        assert_eq!(link_oficial(Categoria::Audio, Some("Realtek Semiconductor Corp.")).unwrap().dominio, "realtek.com");
        assert_eq!(link_oficial(Categoria::Rede, Some("Intel(R) Corporation")).unwrap().rotulo, "Página oficial da Intel");
        assert_eq!(link_oficial(Categoria::Video, Some("Advanced Micro Devices, Inc.")).unwrap().rotulo, "Página oficial da AMD");
        assert_eq!(link_oficial(Categoria::Video, Some("AMD")).unwrap().dominio, "amd.com");
    }

    #[test]
    fn link_nao_sai_de_texto_livre_nem_de_palavra_parcial() {
        assert_eq!(link_oficial(Categoria::Video, Some("Fabricante Desconhecido")), None);
        assert_eq!(link_oficial(Categoria::Video, Some("Intelligent Systems")), None);
        assert_eq!(link_oficial(Categoria::Video, Some("Matiz Ltda")), None);
        assert_eq!(link_oficial(Categoria::Video, Some("Samsung Display")), None);
        // Texto que parece URL: o link continua sendo o fixo, ou nenhum
        assert_eq!(link_oficial(Categoria::Video, Some("evil.com/nvidia")).unwrap().url, "https://www.nvidia.com/drivers");
        assert_eq!(link_oficial(Categoria::Video, Some("")), None);
        assert_eq!(link_oficial(Categoria::Video, None), None);
    }

    #[test]
    fn permissao_de_abrir_url_cobre_so_os_enderecos_da_lista_fechada() {
        let capacidade: serde_json::Value = serde_json::from_str(include_str!("../../capabilities/default.json")).unwrap();
        let permissoes = capacidade["permissions"].as_array().unwrap();
        // Nada de permissão ampla, de abrir caminho local ou de revelar arquivo
        let texto = capacidade.to_string();
        assert!(!texto.contains("opener:default"));
        assert!(!texto.contains("open-path") && !texto.contains("reveal"));
        let abrir: Vec<_> = permissoes.iter().filter(|p| p["identifier"] == "opener:allow-open-url").collect();
        assert_eq!(abrir.len(), 1);
        let mut permitidos: Vec<String> =
            abrir[0]["allow"].as_array().unwrap().iter().map(|e| e["url"].as_str().unwrap().to_string()).collect();
        let mut esperados: Vec<String> = LINKS
            .iter()
            .map(|f| {
                let host = f.url.strip_prefix("https://").unwrap().split('/').next().unwrap();
                assert!(host.ends_with(f.dominio), "{host} fora de {}", f.dominio);
                format!("https://{host}/*")
            })
            .collect();
        permitidos.sort();
        esperados.sort();
        assert_eq!(permitidos, esperados);
    }

    #[test]
    fn link_so_nas_categorias_de_video_rede_e_audio() {
        assert_eq!(link_oficial(Categoria::Outro, Some("Intel")), None);
    }

    #[test]
    fn data_cim_vira_iso() {
        assert_eq!(data_iso("20261021000000.000000+000").as_deref(), Some("2026-10-21"));
        assert_eq!(data_iso("19900101").as_deref(), Some("1990-01-01"));
    }

    #[test]
    fn data_invalida_vira_nada() {
        for ruim in ["", "2026", "abcdefgh", "20261321000000.000000+000", "20261000", "20261032", "00000000000000.000000+000", "18991231"] {
            assert_eq!(data_iso(ruim), None, "{ruim}");
        }
        // Texto multibyte nos 8 primeiros bytes não pode derrubar o app
        assert_eq!(data_iso("áéíóúáéíóú"), None);
    }

    #[test]
    fn seleciona_video_rede_audio_e_nao_assinado_na_ordem() {
        let lista = selecionar(vec![
            bruto("Monitor de sensores", "", "1.0.0.3", "20220211000000.000000+000", Some(false), "SYSTEM"),
            bruto("Realtek High Definition Audio", "Realtek Semiconductor Corp.", "6.0.9671.1", "20260302000000.000000+000", Some(true), "MEDIA"),
            bruto("Intel Wi-Fi 6E AX211", "Intel Corporation", "23.60.1.2", "20260814000000.000000+000", Some(true), "NET"),
            bruto("NVIDIA GeForce RTX 4070", "NVIDIA", "560.94", "20261021000000.000000+000", Some(true), "DISPLAY"),
            bruto("Controlador de teclado", "Fabricante", "1.0", "20200101000000.000000+000", Some(true), "KEYBOARD"),
        ]);
        let nomes: Vec<&str> = lista.iter().map(|d| d.nome.as_str()).collect();
        assert_eq!(nomes, ["NVIDIA GeForce RTX 4070", "Intel Wi-Fi 6E AX211", "Realtek High Definition Audio", "Monitor de sensores"]);
        assert_eq!(lista[0].data, "2026-10-21");
        assert_eq!(lista[0].link.as_ref().unwrap().dominio, "nvidia.com");
        assert_eq!(lista[3].fabricante, None, "fabricante vazio fica sem fabricante");
        assert_eq!(lista[3].assinado, Some(false));
        assert!(lista[3].link.is_none());
    }

    #[test]
    fn descarta_sem_nome_versao_ou_data_legivel() {
        let mut sem_nome = bruto("x", "NVIDIA", "1", "20260101000000.000000+000", Some(true), "DISPLAY");
        sem_nome.nome = None;
        let mut sem_versao = bruto("Placa", "NVIDIA", "  ", "20260101000000.000000+000", Some(true), "DISPLAY");
        sem_versao.versao = Some("  ".into());
        let sem_data = bruto("Placa B", "NVIDIA", "1", "lixo", Some(true), "DISPLAY");
        let mut sem_data_nenhuma = bruto("Placa C", "NVIDIA", "1", "", Some(true), "DISPLAY");
        sem_data_nenhuma.data = None;
        assert!(selecionar(vec![sem_nome, sem_versao, sem_data, sem_data_nenhuma]).is_empty());
        assert!(selecionar(vec![]).is_empty());
    }

    #[test]
    fn microsoft_so_aparece_se_nao_for_assinado_e_repetido_so_uma_vez() {
        let lista = selecionar(vec![
            bruto("WAN Miniport (IP)", "Microsoft", "10.0.1", "20210101000000.000000+000", Some(true), "NET"),
            bruto("Driver antigo da Microsoft", "Microsoft Corporation", "1.0", "20100101000000.000000+000", Some(false), "SYSTEM"),
            bruto("Placa X", "NVIDIA", "1", "20260101000000.000000+000", Some(true), "DISPLAY"),
            bruto("Placa X", "NVIDIA", "1", "20260101000000.000000+000", Some(true), "DISPLAY"),
            bruto("Placa X", "NVIDIA", "2", "20260201000000.000000+000", Some(true), "DISPLAY"),
        ]);
        assert_eq!(lista.len(), 3);
        assert!(lista.iter().all(|d| d.nome != "WAN Miniport (IP)"));
    }

    #[test]
    fn assinatura_nao_informada_nao_conta_como_nao_assinado() {
        let lista = selecionar(vec![bruto("Driver sem info", "Fabricante", "1", "20260101000000.000000+000", None, "SYSTEM")]);
        assert!(lista.is_empty());
        let lista = selecionar(vec![bruto("Placa", "NVIDIA", "1", "20260101000000.000000+000", None, "DISPLAY")]);
        assert_eq!(lista[0].assinado, None);
    }

    #[test]
    fn lista_tem_teto() {
        let muitos = (0..LIMITE_LISTA + 50)
            .map(|i| bruto(&format!("Placa {i}"), "NVIDIA", "1", "20260101000000.000000+000", Some(true), "DISPLAY"))
            .collect();
        assert_eq!(selecionar(muitos).len(), LIMITE_LISTA);
    }
}
