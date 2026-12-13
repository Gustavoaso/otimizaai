//! Varreduras recentes do Explorar disco: as últimas pastas analisadas, guardadas na tabela
//! `configuracao` (só caminho, data e tamanho; nunca o conteúdo).

use crate::historico::db::Db;
use serde::{Deserialize, Serialize};

const CHAVE: &str = "explorar_recentes";
const MAXIMO: usize = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recente {
    pub caminho: String,
    /// Segundos desde 1970
    pub quando: i64,
    pub bytes: u64,
}

/// Ausente ou ilegível vira lista vazia; nunca impede a tela de abrir
pub fn carregar(db: &Db) -> Vec<Recente> {
    db.ler_config(CHAVE)
        .ok()
        .flatten()
        .and_then(|texto| serde_json::from_str(&texto).ok())
        .unwrap_or_default()
}

/// Põe a pasta no topo; a mesma pasta não aparece duas vezes e a lista guarda só as últimas 5
pub fn registrar(db: &Db, nova: Recente) -> Result<(), String> {
    let mut lista = carregar(db);
    lista.retain(|r| r.caminho != nova.caminho);
    lista.insert(0, nova);
    lista.truncate(MAXIMO);
    let texto = serde_json::to_string(&lista).map_err(|e| e.to_string())?;
    db.gravar_configs(&[(CHAVE, texto)]).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    fn recente(caminho: &str, quando: i64) -> Recente {
        Recente { caminho: caminho.into(), quando, bytes: 10 }
    }

    #[test]
    fn sem_registro_a_lista_e_vazia() {
        assert!(carregar(&db()).is_empty());
    }

    #[test]
    fn a_mais_nova_vem_primeiro_e_repetida_sobe_sem_duplicar() {
        let db = db();
        registrar(&db, recente("/demo/a", 1)).unwrap();
        registrar(&db, recente("/demo/b", 2)).unwrap();
        registrar(&db, recente("/demo/a", 3)).unwrap();

        let lista = carregar(&db);

        assert_eq!(lista.iter().map(|r| r.caminho.as_str()).collect::<Vec<_>>(), ["/demo/a", "/demo/b"]);
        assert_eq!(lista[0].quando, 3);
    }

    #[test]
    fn guarda_so_as_cinco_ultimas() {
        let db = db();
        for i in 0..7 {
            registrar(&db, recente(&format!("/demo/{i}"), i)).unwrap();
        }

        let lista = carregar(&db);

        assert_eq!(lista.len(), 5);
        assert_eq!(lista[0].caminho, "/demo/6");
        assert_eq!(lista[4].caminho, "/demo/2");
    }

    #[test]
    fn valor_corrompido_no_banco_vira_lista_vazia() {
        let db = db();
        db.gravar_configs(&[(CHAVE, "isto não é json".to_string())]).unwrap();

        assert!(carregar(&db).is_empty());
    }
}
