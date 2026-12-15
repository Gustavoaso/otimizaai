//! Tabela de níveis de CPU e de GPU (1 a 10), embutida no app (D-036, D-048).
//!
//! PREMISSA: os níveis são uma curadoria própria e aproximada do desempenho relativo em jogos
//! (1 = gráfico integrado básico, 10 = topo de linha), não uma cópia de PassMark ou TechPowerUp
//! (descartados em D-036). Placas e processadores lançados depois da curadoria ficam fora da
//! tabela de propósito: o app diz "não sei avaliar" em vez de chutar. Só modelos de desktop e
//! Apple Silicon: variantes de notebook (sufixo U/H/P, "Laptop", "Max-Q") não casam com a versão
//! de desktop, para não superestimar.

/// Texto sem acento, minúsculo, só letras e números separados por um espaço
pub fn normalizar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut separador = true;
    for c in texto.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            outro => outro,
        };
        if c.is_ascii_alphanumeric() {
            saida.push(c);
            separador = false;
        } else if !separador {
            saida.push(' ');
            separador = true;
        }
    }
    saida.trim_end().to_string()
}

/// Letras que podem vir depois do número do modelo sem mudar de classe (8400F, 12600KF, 5600G)
const SUFIXOS_DESKTOP: &[&str] = &["f", "k", "kf", "ks", "t", "g", "ge", "x", "xt", "gt"];

const MARCAS_DE_NOTEBOOK: &[&str] = &["laptop", "mobile", "max q", "notebook"];

/// Maior padrão da tabela que aparece em `texto` como modelo inteiro. Devolve o tamanho do padrão
/// e o índice da linha: o mais específico vence ("rtx 4070 ti" sobre "rtx 4070")
fn melhor_casamento<T>(texto: &str, linhas: &[T], padrao: impl Fn(&T) -> &str) -> Option<usize> {
    let texto = normalizar(texto);
    if MARCAS_DE_NOTEBOOK.iter().any(|m| texto.contains(m)) {
        return None;
    }
    let mut melhor: Option<(usize, usize)> = None;
    for (i, linha) in linhas.iter().enumerate() {
        let p = padrao(linha);
        if melhor.is_some_and(|(tam, _)| p.len() <= tam) || !contem_modelo(&texto, p) {
            continue;
        }
        melhor = Some((p.len(), i));
    }
    melhor.map(|(_, i)| i)
}

/// `padrao` aparece em `texto` começando numa palavra e sem continuar em outro número ou numa
/// letra de notebook ("i7 12700" não casa com "i7 12700h")
fn contem_modelo(texto: &str, padrao: &str) -> bool {
    let mut inicio = 0;
    while let Some(pos) = texto[inicio..].find(padrao) {
        let de = inicio + pos;
        let ate = de + padrao.len();
        let antes_ok = de == 0 || texto.as_bytes()[de - 1] == b' ';
        let resto = &texto[ate..];
        let depois_ok = match resto.chars().next() {
            None | Some(' ') => true,
            Some(c) if c.is_ascii_digit() => false,
            Some(_) => {
                let letras: String = resto.chars().take_while(char::is_ascii_alphabetic).collect();
                SUFIXOS_DESKTOP.contains(&letras.as_str()) && !resto[letras.len()..].starts_with(|c: char| c.is_ascii_digit())
            }
        };
        if antes_ok && depois_ok {
            return true;
        }
        inicio = de + 1;
    }
    false
}

// ---- CPU ----

/// (padrão normalizado, nível)
const CPUS: &[(&str, u8)] = &[
    // Nível 10
    ("ryzen 9 9950x3d", 10), ("ryzen 9 9950x", 10), ("ryzen 7 9800x3d", 10), ("ryzen 9 7950x3d", 10),
    ("ryzen 9 7950x", 10), ("ultra 9 285k", 10), ("i9 14900k", 10), ("i9 13900k", 10),
    // Nível 9
    ("ryzen 7 7800x3d", 9), ("ryzen 9 9900x", 9), ("ryzen 9 7900x3d", 9), ("ryzen 9 7900x", 9),
    ("ryzen 7 9700x", 9), ("ryzen 7 5800x3d", 9), ("ryzen 9 5950x", 9), ("ultra 7 265k", 9),
    ("i7 14700k", 9), ("i7 13700k", 9), ("i9 12900k", 9),
    // Nível 8
    ("ryzen 7 7700x", 8), ("ryzen 7 7700", 8), ("ryzen 5 9600x", 8), ("ryzen 5 7600x", 8),
    ("ryzen 5 7600", 8), ("ryzen 7 5800x", 8), ("ryzen 9 5900x", 8), ("ultra 5 245k", 8),
    ("i5 14600k", 8), ("i5 14400", 8), ("i5 13600k", 8), ("i5 13400", 8), ("i7 12700k", 8),
    ("i7 12700", 8), ("i9 11900k", 8), ("i7 11700k", 8), ("i9 10900k", 8),
    // Nível 7
    ("ryzen 7 5700x", 7), ("ryzen 7 5700g", 7), ("ryzen 5 5600x", 7), ("ryzen 5 5600", 7),
    ("ryzen 5 5500", 7), ("ryzen 7 3800x", 7), ("ryzen 7 3700x", 7), ("i5 12600k", 7),
    ("i5 12600", 7), ("i5 12400", 7), ("i5 11600k", 7), ("i5 11400", 7), ("i7 10700k", 7),
    ("i7 10700", 7), ("i7 9700k", 7), ("i9 9900k", 7), ("i3 12100", 6),
    // Nível 6
    ("ryzen 5 3600x", 6), ("ryzen 3 3300x", 6), ("ryzen 5 3600", 6), ("ryzen 7 2700x", 6), ("ryzen 7 2700", 6),
    ("i5 10600k", 6), ("i5 10400", 6), ("i7 9700", 6), ("i5 9600k", 6), ("i7 8700k", 6),
    ("i7 8700", 6), ("i3 10100", 5),
    // Nível 5
    ("ryzen 5 3500", 5), ("ryzen 5 2600x", 5), ("ryzen 5 2600", 5), ("ryzen 7 1700", 5),
    ("i5 9400", 5), ("i5 8600k", 5), ("i5 8400", 5), ("i7 7700k", 5), ("i7 7700", 5),
    ("i3 9100", 4), ("i3 8100", 4),
    // Nível 4
    ("ryzen 5 1600", 4), ("ryzen 5 1500x", 4), ("i7 6700k", 4), ("i7 6700", 4), ("i7 4790k", 4),
    ("i7 4790", 4), ("i5 7600k", 4), ("i5 7500", 4), ("i5 6600k", 4), ("i5 6600", 4),
    // Nível 3
    ("ryzen 5 1400", 3), ("ryzen 3 1300x", 3), ("ryzen 3 1200", 3), ("i7 4770k", 3), ("i7 4770", 3),
    ("i5 4690k", 3), ("i5 4690", 3), ("i5 4670k", 3), ("i5 4590", 3), ("i5 4460", 3), ("i5 3570k", 3),
    ("i5 3470", 3), ("i3 7100", 3), ("i3 6300", 3), ("i3 6100", 3), ("fx 8350", 3), ("i5 8250u", 3),
    ("i7 8550u", 3),
    // Nível 2
    ("fx 6300", 2), ("fx 4350", 2), ("i5 2500k", 2), ("i7 2600k", 2), ("i3 4160", 2), ("i5 750", 2),
    ("i5 7200u", 2), ("i7 7500u", 2), ("core 2 quad q6600", 2), ("phenom 9850", 2),
    // Nível 1
    ("pentium", 1), ("celeron", 1),
    // Apple Silicon (o chip é CPU e GPU ao mesmo tempo)
    ("apple m1 ultra", 9), ("apple m1 max", 8), ("apple m1 pro", 8), ("apple m1", 7),
    ("apple m2 ultra", 10), ("apple m2 max", 9), ("apple m2 pro", 9), ("apple m2", 8),
    ("apple m3 max", 10), ("apple m3 pro", 9), ("apple m3", 9),
    ("apple m4 max", 10), ("apple m4 pro", 10), ("apple m4", 9),
];

/// Nível (1 a 10) de um processador pelo nome; `None` se o modelo não está na tabela
pub fn nivel_cpu(nome: &str) -> Option<u8> {
    melhor_casamento(nome, CPUS, |l| l.0).map(|i| CPUS[i].1)
}

// ---- GPU ----

/// Uma placa da tabela. `vram_gb` 0 = memória unificada (Apple Silicon)
#[derive(Debug, Clone, Copy)]
pub struct Placa {
    pub fabricante: &'static str,
    pub nome: &'static str,
    pub padrao: &'static str,
    pub nivel: u8,
    pub vram_gb: u32,
    pub integrada: bool,
}

const fn d(fabricante: &'static str, nome: &'static str, padrao: &'static str, nivel: u8, vram_gb: u32) -> Placa {
    Placa { fabricante, nome, padrao, nivel, vram_gb, integrada: false }
}

const fn i(fabricante: &'static str, nome: &'static str, padrao: &'static str, nivel: u8, vram_gb: u32) -> Placa {
    Placa { fabricante, nome, padrao, nivel, vram_gb, integrada: true }
}

const N: &str = "NVIDIA";
const A: &str = "AMD";
const I: &str = "Intel";
const M: &str = "Apple";

pub const PLACAS: &[Placa] = &[
    // NVIDIA
    d(N, "GeForce GTX 650", "gtx 650", 1, 1), d(N, "GeForce GTX 660", "gtx 660", 2, 2),
    d(N, "GeForce GTX 750 Ti", "gtx 750 ti", 2, 2), d(N, "GeForce GTX 760", "gtx 760", 2, 2),
    d(N, "GeForce GTX 770", "gtx 770", 3, 2), d(N, "GeForce GTX 780", "gtx 780", 3, 3),
    d(N, "GeForce GT 1030", "gt 1030", 2, 2), d(N, "GeForce GTX 950", "gtx 950", 3, 2),
    d(N, "GeForce GTX 960", "gtx 960", 3, 2), d(N, "GeForce GTX 970", "gtx 970", 4, 4),
    d(N, "GeForce GTX 980", "gtx 980", 4, 4), d(N, "GeForce GTX 980 Ti", "gtx 980 ti", 5, 6),
    d(N, "GeForce GTX 1050", "gtx 1050", 3, 2), d(N, "GeForce GTX 1050 Ti", "gtx 1050 ti", 3, 4),
    d(N, "GeForce GTX 1060 3 GB", "gtx 1060 3gb", 4, 3), d(N, "GeForce GTX 1060", "gtx 1060", 4, 6),
    d(N, "GeForce GTX 1070", "gtx 1070", 5, 8), d(N, "GeForce GTX 1070 Ti", "gtx 1070 ti", 5, 8),
    d(N, "GeForce GTX 1080", "gtx 1080", 6, 8), d(N, "GeForce GTX 1080 Ti", "gtx 1080 ti", 6, 11),
    d(N, "GeForce GTX 1650", "gtx 1650", 4, 4), d(N, "GeForce GTX 1650 Super", "gtx 1650 super", 4, 4),
    d(N, "GeForce GTX 1660", "gtx 1660", 5, 6), d(N, "GeForce GTX 1660 Super", "gtx 1660 super", 5, 6),
    d(N, "GeForce GTX 1660 Ti", "gtx 1660 ti", 5, 6), d(N, "GeForce RTX 2060", "rtx 2060", 6, 6),
    d(N, "GeForce RTX 2060 Super", "rtx 2060 super", 6, 8), d(N, "GeForce RTX 2070", "rtx 2070", 7, 8),
    d(N, "GeForce RTX 2070 Super", "rtx 2070 super", 7, 8), d(N, "GeForce RTX 2080", "rtx 2080", 7, 8),
    d(N, "GeForce RTX 2080 Super", "rtx 2080 super", 7, 8), d(N, "GeForce RTX 2080 Ti", "rtx 2080 ti", 8, 11),
    d(N, "GeForce RTX 3050", "rtx 3050", 5, 8), d(N, "GeForce RTX 3060", "rtx 3060", 7, 12),
    d(N, "GeForce RTX 3060 Ti", "rtx 3060 ti", 7, 8), d(N, "GeForce RTX 3070", "rtx 3070", 8, 8),
    d(N, "GeForce RTX 3070 Ti", "rtx 3070 ti", 8, 8), d(N, "GeForce RTX 3080", "rtx 3080", 9, 10),
    d(N, "GeForce RTX 3080 Ti", "rtx 3080 ti", 9, 12), d(N, "GeForce RTX 3090", "rtx 3090", 9, 24),
    d(N, "GeForce RTX 3090 Ti", "rtx 3090 ti", 10, 24), d(N, "GeForce RTX 4060", "rtx 4060", 7, 8),
    d(N, "GeForce RTX 4060 Ti", "rtx 4060 ti", 8, 8), d(N, "GeForce RTX 4070", "rtx 4070", 8, 12),
    d(N, "GeForce RTX 4070 Super", "rtx 4070 super", 9, 12), d(N, "GeForce RTX 4070 Ti", "rtx 4070 ti", 9, 12),
    d(N, "GeForce RTX 4070 Ti Super", "rtx 4070 ti super", 9, 16), d(N, "GeForce RTX 4080", "rtx 4080", 10, 16),
    d(N, "GeForce RTX 4080 Super", "rtx 4080 super", 10, 16), d(N, "GeForce RTX 4090", "rtx 4090", 10, 24),
    // AMD
    d(A, "Radeon HD 7870", "hd 7870", 2, 2), d(A, "Radeon R9 280", "r9 280", 3, 3),
    d(A, "Radeon R9 290", "r9 290", 4, 4), d(A, "Radeon R9 390", "r9 390", 4, 8),
    d(A, "Radeon RX 460", "rx 460", 3, 4), d(A, "Radeon RX 470", "rx 470", 4, 4),
    d(A, "Radeon RX 480", "rx 480", 4, 8), d(A, "Radeon RX 550", "rx 550", 2, 2),
    d(A, "Radeon RX 560", "rx 560", 3, 4), d(A, "Radeon RX 570", "rx 570", 4, 4),
    d(A, "Radeon RX 580", "rx 580", 5, 8), d(A, "Radeon RX 590", "rx 590", 5, 8),
    d(A, "Radeon RX Vega 56", "vega 56", 5, 8), d(A, "Radeon RX Vega 64", "vega 64", 6, 8),
    d(A, "Radeon RX 5500 XT", "rx 5500 xt", 5, 8), d(A, "Radeon RX 5600 XT", "rx 5600 xt", 6, 6),
    d(A, "Radeon RX 5700", "rx 5700", 7, 8), d(A, "Radeon RX 5700 XT", "rx 5700 xt", 7, 8),
    d(A, "Radeon RX 6500 XT", "rx 6500 xt", 5, 4), d(A, "Radeon RX 6600", "rx 6600", 7, 8),
    d(A, "Radeon RX 6600 XT", "rx 6600 xt", 7, 8), d(A, "Radeon RX 6650 XT", "rx 6650 xt", 7, 8),
    d(A, "Radeon RX 6700 XT", "rx 6700 xt", 8, 12), d(A, "Radeon RX 6750 XT", "rx 6750 xt", 8, 12),
    d(A, "Radeon RX 6800", "rx 6800", 9, 16), d(A, "Radeon RX 6800 XT", "rx 6800 xt", 9, 16),
    d(A, "Radeon RX 6900 XT", "rx 6900 xt", 9, 16), d(A, "Radeon RX 6950 XT", "rx 6950 xt", 10, 16),
    d(A, "Radeon RX 7600", "rx 7600", 7, 8), d(A, "Radeon RX 7600 XT", "rx 7600 xt", 7, 16),
    d(A, "Radeon RX 7700 XT", "rx 7700 xt", 8, 12), d(A, "Radeon RX 7800 XT", "rx 7800 xt", 9, 16),
    d(A, "Radeon RX 7900 GRE", "rx 7900 gre", 9, 16), d(A, "Radeon RX 7900 XT", "rx 7900 xt", 10, 20),
    d(A, "Radeon RX 7900 XTX", "rx 7900 xtx", 10, 24),
    // Intel Arc (placa dedicada)
    d(I, "Arc A380", "arc a380", 3, 6), d(I, "Arc A580", "arc a580", 5, 8),
    d(I, "Arc A750", "arc a750", 6, 8), d(I, "Arc A770", "arc a770", 7, 16),
    d(I, "Arc B580", "arc b580", 7, 12),
    // Integradas (a memória é parte da RAM; o valor é só o que a tabela assume)
    i(I, "Intel HD Graphics", "hd graphics", 1, 1), i(I, "Intel UHD Graphics", "uhd graphics", 1, 1),
    i(I, "Intel Iris Xe", "iris xe", 2, 2), i(A, "Radeon Vega 8", "vega 8", 2, 2),
    i(A, "Radeon Vega 11", "vega 11", 2, 2), i(A, "Radeon Graphics (integrada)", "radeon graphics", 2, 2),
    i(A, "Radeon Graphics (integrada)", "radeon tm graphics", 2, 2),
    // Apple Silicon: memória unificada (vram_gb 0)
    i(M, "Apple M1", "apple m1", 3, 0), i(M, "Apple M1 Pro", "apple m1 pro", 5, 0),
    i(M, "Apple M1 Max", "apple m1 max", 6, 0), i(M, "Apple M1 Ultra", "apple m1 ultra", 8, 0),
    i(M, "Apple M2", "apple m2", 4, 0), i(M, "Apple M2 Pro", "apple m2 pro", 5, 0),
    i(M, "Apple M2 Max", "apple m2 max", 7, 0), i(M, "Apple M2 Ultra", "apple m2 ultra", 9, 0),
    i(M, "Apple M3", "apple m3", 5, 0), i(M, "Apple M3 Pro", "apple m3 pro", 5, 0),
    i(M, "Apple M3 Max", "apple m3 max", 8, 0), i(M, "Apple M4", "apple m4", 5, 0),
    i(M, "Apple M4 Pro", "apple m4 pro", 6, 0), i(M, "Apple M4 Max", "apple m4 max", 8, 0),
];

/// Placa da tabela que corresponde ao nome; `None` se o modelo não está na tabela
pub fn achar_placa(nome: &str) -> Option<&'static Placa> {
    melhor_casamento(nome, PLACAS, |p| p.padrao).map(|i| &PLACAS[i])
}

/// Nível de um requisito escrito como "GTX 1060 6GB ou RX 580 8GB" (ou "i7-6700 / Ryzen 5 1600"):
/// vale a alternativa mais fraca, a que basta para cumprir o requisito. `None` se alguma não
/// está na tabela
pub fn nivel_do_requisito(texto: &str, nivel_de: impl Fn(&str) -> Option<u8>) -> Option<u8> {
    let mut menor: Option<u8> = None;
    for parte in texto.replace(" ou ", "|").replace('/', "|").split('|') {
        let parte = parte.trim();
        if parte.is_empty() {
            continue;
        }
        let nivel = nivel_de(parte)?;
        menor = Some(menor.map_or(nivel, |m| m.min(nivel)));
    }
    menor
}

/// Id estável de uma placa para a tela escolher na lista
pub fn id_da_placa(placa: &Placa) -> String {
    normalizar(placa.nome).replace(' ', "-")
}

/// Placas que o usuário pode escolher quando o app não detecta a dele: só as dedicadas (as
/// integradas e o Apple Silicon vêm do próprio sistema)
pub fn placas_escolhiveis() -> Vec<&'static Placa> {
    PLACAS.iter().filter(|p| !p.integrada).collect()
}

pub fn placa_por_id(id: &str) -> Option<&'static Placa> {
    placas_escolhiveis().into_iter().find(|p| id_da_placa(p) == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizar_tira_acento_marca_e_simbolos() {
        assert_eq!(normalizar("Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz"), "intel r core tm i5 8400 cpu 2 80ghz");
        assert_eq!(normalizar("  Cyber  Rônin!! "), "cyber ronin");
        assert_eq!(normalizar(""), "");
    }

    #[test]
    fn cpu_pelo_nome_que_o_sistema_devolve() {
        assert_eq!(nivel_cpu("AMD Ryzen 7 7800X3D 8-Core Processor"), Some(9));
        assert_eq!(nivel_cpu("Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz"), Some(5));
        assert_eq!(nivel_cpu("AMD Ryzen 5 3600 6-Core Processor"), Some(6));
        assert_eq!(nivel_cpu("Intel(R) Core(TM) i5-12400F"), Some(7));
        assert_eq!(nivel_cpu("Apple M2 Pro"), Some(9));
    }

    #[test]
    fn cpu_fora_da_tabela_ou_de_notebook_nao_casa() {
        // Modelo futuro, notebook, vazio e lixo: sem nível (nunca um chute)
        assert_eq!(nivel_cpu("AMD Ryzen 9 11950X"), None);
        assert_eq!(nivel_cpu("Intel(R) Core(TM) i7-12700H"), None);
        assert_eq!(nivel_cpu("AMD Ryzen 7 5800H with Radeon Graphics"), None);
        assert_eq!(nivel_cpu(""), None);
        assert_eq!(nivel_cpu("???"), None);
    }

    #[test]
    fn cpu_o_modelo_inteiro_vale_e_nao_o_prefixo() {
        // "5800x3d" não pode virar "5800x", nem "i5 12400" casar com "i5 124000"
        assert_eq!(nivel_cpu("Ryzen 7 5800X3D"), Some(9));
        assert_eq!(nivel_cpu("Ryzen 7 5800X"), Some(8));
        assert_eq!(nivel_cpu("Core i5-124000"), None);
        // U de notebook não casa com o i5 8400 de desktop nem com outro
        assert_eq!(nivel_cpu("Core i5-7200U"), Some(2));
        assert_eq!(nivel_cpu("Core i5-8400T"), Some(5));
    }

    #[test]
    fn gpu_o_mais_especifico_vence() {
        assert_eq!(achar_placa("NVIDIA GeForce RTX 4070").map(|p| p.nivel), Some(8));
        assert_eq!(achar_placa("NVIDIA GeForce RTX 4070 Ti SUPER").map(|p| p.nivel), Some(9));
        assert_eq!(achar_placa("AMD Radeon RX 6600 XT").map(|p| p.nome), Some("Radeon RX 6600 XT"));
        assert_eq!(achar_placa("AMD Radeon RX 6600").map(|p| p.nome), Some("Radeon RX 6600"));
        assert_eq!(achar_placa("NVIDIA GeForce GTX 1060 3GB").map(|p| p.vram_gb), Some(3));
        assert_eq!(achar_placa("NVIDIA GeForce GTX 1060 6GB").map(|p| p.vram_gb), Some(6));
    }

    #[test]
    fn gpu_nova_demais_de_notebook_ou_vazia_nao_casa() {
        assert_eq!(achar_placa("NVIDIA GeForce RTX 5070 Ti").map(|p| p.nivel), None);
        assert!(achar_placa("NVIDIA GeForce RTX 4070 Laptop GPU").is_none());
        assert!(achar_placa("NVIDIA GeForce RTX 3060 Max-Q").is_none());
        assert!(achar_placa("").is_none());
        assert!(achar_placa("Microsoft Basic Display Adapter").is_none());
    }

    #[test]
    fn gpu_integrada_e_apple() {
        let uhd = achar_placa("Intel(R) UHD Graphics 630").expect("UHD");
        assert!(uhd.integrada);
        assert_eq!(uhd.nivel, 1);
        let m2 = achar_placa("Apple M2 Pro").expect("M2 Pro");
        assert_eq!((m2.nivel, m2.vram_gb), (5, 0));
    }

    #[test]
    fn requisito_com_alternativas_vale_a_mais_fraca() {
        let gpu = |t: &str| achar_placa(t).map(|p| p.nivel);
        // GTX 1060 (4) ou RX 580 (5): basta a de nível 4
        assert_eq!(nivel_do_requisito("GTX 1060 6GB ou RX 580 8GB", gpu), Some(4));
        assert_eq!(nivel_do_requisito("RTX 2060 Super / RX 5700 XT", gpu), Some(6));
        assert_eq!(nivel_do_requisito("GTX 1060", gpu), Some(4));
        // Uma alternativa fora da tabela: sem nível
        assert_eq!(nivel_do_requisito("GTX 1060 ou RTX 9090", gpu), None);
        assert_eq!(nivel_do_requisito("", gpu), None);
    }

    #[test]
    fn tabela_sem_repeticao_de_padrao_e_com_niveis_validos() {
        for (i, a) in PLACAS.iter().enumerate() {
            assert!((1..=10).contains(&a.nivel), "{}", a.nome);
            assert_eq!(a.padrao, normalizar(a.padrao), "padrão não normalizado: {}", a.padrao);
            for b in &PLACAS[i + 1..] {
                assert_ne!(a.padrao, b.padrao, "padrão repetido: {}", a.padrao);
            }
        }
        for (i, (padrao, nivel)) in CPUS.iter().enumerate() {
            assert!((1..=10).contains(nivel), "{padrao}");
            assert_eq!(*padrao, normalizar(padrao), "padrão não normalizado: {padrao}");
            assert!(!CPUS[i + 1..].iter().any(|(p, _)| p == padrao), "padrão repetido: {padrao}");
        }
    }

    #[test]
    fn ids_das_placas_sao_unicos_e_achaveis() {
        let lista = placas_escolhiveis();
        assert!(lista.len() > 50);
        assert!(lista.iter().all(|p| !p.integrada && p.vram_gb > 0));
        let mut ids: Vec<String> = lista.iter().map(|p| id_da_placa(p)).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), lista.len(), "id repetido");
        assert_eq!(placa_por_id("geforce-rtx-4070").map(|p| p.nivel), Some(8));
        assert!(placa_por_id("nao-existe").is_none());
        assert!(placa_por_id("").is_none());
    }
}
