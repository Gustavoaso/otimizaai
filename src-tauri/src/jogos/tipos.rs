//! Tipos do "Vai rodar?". O que vai para a tela usa nomes em snake_case, como os outros commands.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Veredito {
    Roda,
    RodaComAjustes,
    ProvavelmenteNaoRoda,
    NaoSeiAvaliar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultadoCriterio {
    AtendeRecomendado,
    SoMinimo,
    AbaixoMinimo,
    /// Foi lido, mas o app não consegue comparar (fora da tabela, sem placa detectada, outro sistema)
    NaoSeiAvaliar,
    /// A leitura falhou
    NaoLido,
}

/// Windows exigido. O catálogo só cobre Windows 10 e 11 (64 bits)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoMinimo {
    Win10,
    Win11,
}

impl SoMinimo {
    pub fn texto(self) -> &'static str {
        match self {
            SoMinimo::Win10 => "Win 10 64-bit",
            SoMinimo::Win11 => "Win 11",
        }
    }
}

/// Um degrau de requisitos (mínimo ou recomendado). CPU e GPU são nomes de modelo, como na loja:
/// o nível sai da tabela de `niveis`
#[derive(Debug, Clone, Copy)]
pub struct Requisitos {
    pub cpu: &'static str,
    pub gpu: &'static str,
    pub vram_gb: u32,
    pub ram_gb: u32,
    pub disco_gb: u32,
    pub ssd: bool,
    pub so: SoMinimo,
}

/// Faixa de FPS de jogo da lista curada com medições próprias (RN26). Nunca um número exato
#[derive(Debug, Clone, Copy, Serialize)]
pub struct FaixaFps {
    pub min: u32,
    pub max: u32,
    /// Em que configuração a faixa vale, ex.: "1080p, ajustes médios"
    pub contexto: &'static str,
    pub confianca: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Jogo {
    pub id: &'static str,
    pub nome: &'static str,
    pub steam_app_id: Option<u32>,
    pub genero: &'static str,
    pub ano: u16,
    pub minimo: Requisitos,
    pub recomendado: Requisitos,
    pub faixa_fps: Option<FaixaFps>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JogoResumo {
    pub id: String,
    pub nome: String,
    pub steam_app_id: Option<u32>,
    pub genero: String,
    pub ano: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoBusca {
    pub jogos: Vec<JogoResumo>,
    /// Só quando `jogos` vem vazio de uma busca com texto: nomes parecidos
    pub parecidos: Vec<JogoResumo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlacaCatalogo {
    pub id: String,
    pub nome: String,
    pub fabricante: String,
    pub nivel: u8,
    pub vram_gb: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Criterio {
    /// "cpu", "gpu", "vram", "ram", "disco" ou "so"
    pub id: &'static str,
    pub rotulo: &'static str,
    /// O que foi lido neste computador; `None` se não foi lido
    pub seu_pc: Option<String>,
    /// Linha de apoio sob o valor ("nível 9 de 10", "informada por você")
    pub detalhe: Option<String>,
    pub minimo: String,
    pub recomendado: String,
    pub resultado: ResultadoCriterio,
}

#[derive(Debug, Clone, Serialize)]
pub struct Avaliacao {
    pub jogo: JogoResumo,
    pub veredito: Veredito,
    pub resumo: String,
    pub criterios: Vec<Criterio>,
    /// Só jogo da lista curada; sempre "estimativa, não medição"
    pub faixa_fps: Option<FaixaFps>,
    /// A placa veio da lista escolhida pelo usuário, não da leitura
    pub placa_informada: bool,
    /// Preenchido quando algum critério não pôde ser lido
    pub erro_leitura: Option<String>,
    /// O que mudaria o resultado, só quando provavelmente não roda
    pub o_que_mudaria: Option<String>,
    pub versao_catalogo: &'static str,
}
