//! Tema da interface (RN19): a escolha do usuário e a persistência no banco local.
//! "Sistema" é resolvido na UI (prefers-color-scheme); aqui só se guarda a escolha.

use crate::historico::db::Db;
use serde::{Deserialize, Serialize};

const CHAVE: &str = "tema";

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tema {
    #[default]
    Escuro,
    Claro,
    Sistema,
}

impl Tema {
    fn como_texto(self) -> &'static str {
        match self {
            Tema::Escuro => "escuro",
            Tema::Claro => "claro",
            Tema::Sistema => "sistema",
        }
    }

    fn de_texto(texto: &str) -> Option<Self> {
        match texto {
            "escuro" => Some(Tema::Escuro),
            "claro" => Some(Tema::Claro),
            "sistema" => Some(Tema::Sistema),
            _ => None,
        }
    }
}

/// Ausente, ilegível ou desconhecido volta ao padrão (Escuro); nunca impede o app de abrir
pub fn carregar(db: &Db) -> Tema {
    db.ler_config(CHAVE).ok().flatten().and_then(|t| Tema::de_texto(&t)).unwrap_or_default()
}

pub fn salvar(db: &Db, tema: Tema) -> Result<(), String> {
    db.gravar_configs(&[(CHAVE, tema.como_texto().to_string())]).map_err(|e| {
        format!("Não foi possível guardar o tema ({e}). Verifique o espaço em disco e tente de novo.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn sem_escolha_guardada_o_padrao_e_escuro() {
        assert_eq!(carregar(&db()), Tema::Escuro);
    }

    #[test]
    fn cada_escolha_volta_igual_depois_de_salva() {
        let db = db();
        for tema in [Tema::Claro, Tema::Sistema, Tema::Escuro] {
            salvar(&db, tema).unwrap();
            assert_eq!(carregar(&db), tema);
        }
    }

    #[test]
    fn valor_desconhecido_no_banco_volta_ao_padrao() {
        let db = db();
        db.gravar_configs(&[(CHAVE, "roxo".to_string())]).unwrap();
        assert_eq!(carregar(&db), Tema::Escuro);
    }

    #[test]
    fn persiste_em_arquivo_apos_reabrir() {
        let caminho = std::env::temp_dir().join(format!("otimizaai-teste-tema-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&caminho);
        salvar(&Db::abrir(&caminho).unwrap(), Tema::Claro).unwrap();
        assert_eq!(carregar(&Db::abrir(&caminho).unwrap()), Tema::Claro);
        let _ = std::fs::remove_file(&caminho);
    }

    #[test]
    fn a_ui_envia_e_recebe_o_nome_em_minusculas() {
        assert_eq!(serde_json::to_string(&Tema::Sistema).unwrap(), "\"sistema\"");
        assert_eq!(serde_json::from_str::<Tema>("\"claro\"").unwrap(), Tema::Claro);
        assert!(serde_json::from_str::<Tema>("\"roxo\"").is_err());
    }
}
