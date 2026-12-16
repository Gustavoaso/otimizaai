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
    /// Nome do anticheat do jogo: com ele o teste de FPS fica desligado até o jogo ser testado (RN25)
    pub anticheat: Option<&'static str>,
    /// "Ajustes que costumam resolver": só para jogo da lista curada, junto com `faixa_fps`
    pub ajustes: Option<&'static str>,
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

/// Medição própria do usuário (RN25) e o erro da estimativa (RN26); só aparece se ele mediu o jogo
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MedicaoPropria {
    pub media_fps: f64,
    /// Erro da faixa estimada em % (`None` se o jogo não é da lista curada)
    pub erro_pct: Option<f64>,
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
    /// Texto técnico do erro de leitura, que a tela mostra só em "Ver detalhes"
    pub erro_detalhe: Option<String>,
    /// "Ajustes que costumam resolver": só jogo da lista curada e com veredito diferente de "roda"
    pub ajustes: Option<String>,
    /// Preenchido pelo command, que lê o banco; a regra pura deixa `None`
    pub medicao_propria: Option<MedicaoPropria>,
    /// O que mudaria o resultado, só quando provavelmente não roda
    pub o_que_mudaria: Option<String>,
    pub versao_catalogo: &'static str,
}
