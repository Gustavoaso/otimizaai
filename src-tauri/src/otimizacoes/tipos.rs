//! Tipos compartilhados dos ajustes (RN24a.1). Enums e valores em snake_case para a tela.

use serde::{Deserialize, Serialize};

pub use crate::limpeza::alvos::So;

/// Lista fechada de ajustes da Onda 1 (D-035): a tela escolhe um destes, nunca um valor ou caminho
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ajuste {
    GameDvr,
    Transparencia,
    IdPublicidade,
    ExperienciasPersonalizadas,
    Dicas,
    AnimacoesDock,
    AnimacoesJanelas,
}

impl Ajuste {
    pub const TODOS: [Ajuste; 7] = [
        Ajuste::GameDvr,
        Ajuste::Transparencia,
        Ajuste::IdPublicidade,
        Ajuste::ExperienciasPersonalizadas,
        Ajuste::Dicas,
        Ajuste::AnimacoesDock,
        Ajuste::AnimacoesJanelas,
    ];

    /// Texto gravado no registro (nunca muda: bancos antigos dependem dele)
    pub fn texto(self) -> &'static str {
        match self {
            Ajuste::GameDvr => "game_dvr",
            Ajuste::Transparencia => "transparencia",
            Ajuste::IdPublicidade => "id_publicidade",
            Ajuste::ExperienciasPersonalizadas => "experiencias_personalizadas",
            Ajuste::Dicas => "dicas",
            Ajuste::AnimacoesDock => "animacoes_dock",
            Ajuste::AnimacoesJanelas => "animacoes_janelas",
        }
    }

    pub fn de_texto(t: &str) -> Option<Ajuste> {
        Ajuste::TODOS.into_iter().find(|a| a.texto() == t)
    }
}

/// Valor guardado de uma configuração do sistema. `None` (fora daqui) = a configuração não existia
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Valor {
    Numero(i64),
    Booleano(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Categoria {
    Desempenho,
    PrivacidadeConforto,
}

/// De onde vem a promessa de ganho (RN20). Ajuste de registro não promete desempenho (RN24a.3)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FonteGanho {
    /// O app mede (RAM livre, número de apps de inicialização)
    Medido,
    SemProva,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Risco {
    Baixo,
    /// Só no Avançado (RN24b)
    Medio,
    Alto,
}

pub fn agora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texto_de_cada_ajuste_volta_ao_mesmo_ajuste() {
        for a in Ajuste::TODOS {
            assert_eq!(Ajuste::de_texto(a.texto()), Some(a));
        }
        assert_eq!(Ajuste::de_texto("rm -rf"), None);
        assert_eq!(Ajuste::de_texto(""), None);
    }

    #[test]
    fn texto_combina_com_o_nome_enviado_a_tela() {
        for a in Ajuste::TODOS {
            assert_eq!(serde_json::to_string(&a).unwrap(), format!("\"{}\"", a.texto()));
        }
    }
}
