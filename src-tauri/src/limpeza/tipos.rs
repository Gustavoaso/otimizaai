//! Tipos que a tela recebe e o banco guarda. Campos em snake_case e enums em snake_case, como no Explorar.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Categoria {
    TemporariosUsuario,
    CacheNavegador,
    RelatoriosFalha,
    CachePorApp,
    Logs,
    Miniaturas,
    Instaladores,
    DocumentosAntigos,
    LixeiraSistema,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confianca {
    Alta,
    Media,
}

impl Categoria {
    /// RN23b.1: Alta vem pré-marcada; Média e a lixeira só em "revisar"
    pub fn confianca(self) -> Confianca {
        match self {
            Categoria::TemporariosUsuario | Categoria::CacheNavegador | Categoria::RelatoriosFalha => {
                Confianca::Alta
            }
            _ => Confianca::Media,
        }
    }

    pub fn texto(self) -> &'static str {
        match self {
            Categoria::TemporariosUsuario => "temporarios_usuario",
            Categoria::CacheNavegador => "cache_navegador",
            Categoria::RelatoriosFalha => "relatorios_falha",
            Categoria::CachePorApp => "cache_por_app",
            Categoria::Logs => "logs",
            Categoria::Miniaturas => "miniaturas",
            Categoria::Instaladores => "instaladores",
            Categoria::DocumentosAntigos => "documentos_antigos",
            Categoria::LixeiraSistema => "lixeira_sistema",
        }
    }

    pub fn de_texto(texto: &str) -> Option<Self> {
        [
            Categoria::TemporariosUsuario,
            Categoria::CacheNavegador,
            Categoria::RelatoriosFalha,
            Categoria::CachePorApp,
            Categoria::Logs,
            Categoria::Miniaturas,
            Categoria::Instaladores,
            Categoria::DocumentosAntigos,
            Categoria::LixeiraSistema,
        ]
        .into_iter()
        .find(|c| c.texto() == texto)
    }

    /// Motivo mostrado ao lado do item; `dias` é a idade mínima da categoria, se houver
    pub fn motivo(self, dias: Option<u64>) -> String {
        let idade = dias.map(|d| format!(" com mais de {d} dias")).unwrap_or_default();
        match self {
            Categoria::TemporariosUsuario => format!("Arquivo temporário{idade}"),
            Categoria::CacheNavegador => "Cache do navegador (não inclui senhas, cookies nem histórico)".into(),
            Categoria::RelatoriosFalha => format!("Relatório de falha{idade}"),
            Categoria::CachePorApp => "Cache de aplicativo; o app recria o que precisar".into(),
            Categoria::Logs => format!("Registro (log){idade}"),
            Categoria::Miniaturas => "Miniaturas de imagens; o sistema recria".into(),
            Categoria::Instaladores => format!("Instalador em Downloads{idade}"),
            Categoria::DocumentosAntigos => format!("Documento em Downloads{idade}"),
            Categoria::LixeiraSistema => "Já está na lixeira do sistema".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoItem {
    Arquivo,
    Pasta,
}

impl TipoItem {
    pub fn texto(self) -> &'static str {
        match self {
            TipoItem::Arquivo => "arquivo",
            TipoItem::Pasta => "pasta",
        }
    }

    pub fn de_texto(texto: &str) -> Self {
        if texto == "pasta" { TipoItem::Pasta } else { TipoItem::Arquivo }
    }
}

/// RN23b.4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoItem {
    Pendente,
    NaLixeira,
    Pulado,
    Restaurado,
    Indisponivel,
    ApagadoDeVez,
}

impl EstadoItem {
    pub fn texto(self) -> &'static str {
        match self {
            EstadoItem::Pendente => "pendente",
            EstadoItem::NaLixeira => "na_lixeira",
            EstadoItem::Pulado => "pulado",
            EstadoItem::Restaurado => "restaurado",
            EstadoItem::Indisponivel => "indisponivel",
            EstadoItem::ApagadoDeVez => "apagado_de_vez",
        }
    }

    pub fn de_texto(texto: &str) -> Option<Self> {
        [
            EstadoItem::Pendente,
            EstadoItem::NaLixeira,
            EstadoItem::Pulado,
            EstadoItem::Restaurado,
            EstadoItem::Indisponivel,
            EstadoItem::ApagadoDeVez,
        ]
        .into_iter()
        .find(|e| e.texto() == texto)
    }
}

/// Parte do item que só o backend conhece e a tela nunca recebe
#[derive(Debug, Clone, Default)]
pub struct Origem {
    /// Raiz permitida do alvo: o item tem de continuar dentro dela (RN23b.3)
    pub raiz: PathBuf,
    /// Data de modificação mais recente do item (e de tudo dentro dele), em segundos
    pub modificado_em: i64,
    /// Só itens da lixeira do sistema
    pub referencia_lixeira: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemPlano {
    pub id: u32,
    pub caminho: String,
    pub nome: String,
    pub tipo: TipoItem,
    pub bytes: u64,
    pub categoria: Categoria,
    pub motivo: String,
    pub confianca: Confianca,
    pub pre_marcado: bool,
    #[serde(skip)]
    pub origem: Origem,
}

#[derive(Debug, Clone, Serialize)]
pub struct Plano {
    pub gerado_em: i64,
    pub itens: Vec<ItemPlano>,
    /// Soma dos itens pré-marcados (Alta)
    pub bytes_alta: u64,
    pub bytes_total: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemPulado {
    pub id: u32,
    pub caminho: String,
    pub motivo: String,
}

/// MB decimais (1 MB = 1 000 000 bytes), uma casa, vírgula e ponto de milhar: "1.234,5 MB"
// PREMISSA: MB decimal, como o limite de 1.000 MB da limpeza automática (RN23b.9)
pub fn formatar_mb(bytes: u64) -> String {
    let decimos = (bytes as u128 + 50_000) / 100_000;
    let inteiro = (decimos / 10).to_string();
    let mut agrupado = String::new();
    for (i, c) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i) % 3 == 0 {
            agrupado.push('.');
        }
        agrupado.push(c);
    }
    format!("{agrupado},{} MB", decimos % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_temporarios_cache_e_falhas_sao_alta() {
        let alta: Vec<_> = [
            Categoria::TemporariosUsuario,
            Categoria::CacheNavegador,
            Categoria::RelatoriosFalha,
        ]
        .into();
        for c in alta {
            assert_eq!(c.confianca(), Confianca::Alta, "{c:?}");
        }
        for c in [
            Categoria::CachePorApp,
            Categoria::Logs,
            Categoria::Miniaturas,
            Categoria::Instaladores,
            Categoria::DocumentosAntigos,
            Categoria::LixeiraSistema,
        ] {
            assert_eq!(c.confianca(), Confianca::Media, "{c:?}");
        }
    }

    #[test]
    fn texto_de_categoria_e_estado_volta_igual() {
        assert_eq!(Categoria::de_texto("logs"), Some(Categoria::Logs));
        assert_eq!(Categoria::de_texto("qualquer"), None);
        assert_eq!(EstadoItem::de_texto("apagado_de_vez"), Some(EstadoItem::ApagadoDeVez));
        assert_eq!(EstadoItem::de_texto(""), None);
    }

    #[test]
    fn formata_mb_com_virgula_e_milhar() {
        assert_eq!(formatar_mb(0), "0,0 MB");
        assert_eq!(formatar_mb(12_340_000), "12,3 MB");
        assert_eq!(formatar_mb(1_234_500_000), "1.234,5 MB");
        assert_eq!(formatar_mb(1_000_000_000), "1.000,0 MB");
    }
}
