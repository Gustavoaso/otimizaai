use rusqlite::{Connection, Result, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub struct Db {
    conn: Connection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PontoHistorico {
    pub timestamp: i64, // Unix timestamp segundos
    pub valor: f64,
}

impl Db {
    pub fn abrir(caminho: &Path) -> Result<Self> {
        // O SQLite cria o arquivo, mas não a pasta; na primeira abertura ela não existe
        if let Some(pasta) = caminho.parent() {
            std::fs::create_dir_all(pasta).map_err(|e| {
                rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                    Some(format!("não foi possível criar {}: {e}", pasta.display())),
                )
            })?;
        }
        let conn = Connection::open(caminho)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS metricas (
                id        INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                tipo      TEXT NOT NULL,
                valor     REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_metricas_tipo_ts
                ON metricas (tipo, timestamp);",
        )?;
        Ok(Db { conn })
    }

    pub fn inserir(&self, tipo: &str, timestamp: i64, valor: f64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO metricas (timestamp, tipo, valor) VALUES (?1, ?2, ?3)",
            params![timestamp, tipo, valor],
        )?;
        Ok(())
    }

    pub fn consultar(&self, tipo: &str, ultimos_segundos: i64) -> Result<Vec<PontoHistorico>> {
        let agora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let desde = agora - ultimos_segundos;
        let mut stmt = self.conn.prepare(
            "SELECT timestamp, valor FROM metricas
             WHERE tipo = ?1 AND timestamp >= ?2
             ORDER BY timestamp ASC",
        )?;
        let pontos = stmt
            .query_map(params![tipo, desde], |row| {
                Ok(PontoHistorico {
                    timestamp: row.get(0)?,
                    valor: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?;
        Ok(pontos)
    }

    pub fn purgar_antigos(&self, reter_segundos: i64) -> Result<usize> {
        let agora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let corte = agora - reter_segundos;
        let n = self.conn.execute(
            "DELETE FROM metricas WHERE timestamp < ?1",
            params![corte],
        )?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_temp() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn abrir_cria_pasta_inexistente() {
        // Reproduz a primeira abertura do app, quando a pasta de dados ainda não existe
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let raiz = std::env::temp_dir()
            .join(format!("otimizaai-teste-{}-{}", std::process::id(), nanos));
        let caminho = raiz.join("sub").join("historico.db");

        let resultado = Db::abrir(&caminho).map(|_| ());
        let criado = caminho.is_file();
        let _ = std::fs::remove_dir_all(&raiz);

        assert!(resultado.is_ok(), "falhou ao abrir: {:?}", resultado);
        assert!(criado);
    }

    #[test]
    fn abrir_recusa_quando_pasta_pai_e_um_arquivo() {
        let arquivo = std::env::temp_dir()
            .join(format!("otimizaai-teste-arquivo-{}", std::process::id()));
        std::fs::write(&arquivo, b"x").unwrap();

        let resultado = Db::abrir(&arquivo.join("historico.db")).map(|_| ());
        let _ = std::fs::remove_file(&arquivo);

        assert!(resultado.is_err());
    }

    #[test]
    fn inserir_e_consultar() {
        let db = db_temp();
        let agora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        db.inserir("cpu_uso", agora, 72.5).unwrap();
        let pontos = db.consultar("cpu_uso", 60).unwrap();
        assert_eq!(pontos.len(), 1);
        assert!((pontos[0].valor - 72.5).abs() < 0.01);
    }

    #[test]
    fn consultar_devolve_erro_em_linha_ilegivel() {
        let db = db_temp();
        // Texto na coluna de valor: o SQLite aceita, a leitura como número falha
        db.conn
            .execute(
                "INSERT INTO metricas (timestamp, tipo, valor) VALUES (?1, 'cpu_uso', 'abc')",
                params![i64::MAX],
            )
            .unwrap();
        assert!(db.consultar("cpu_uso", 60).is_err());
    }

    #[test]
    fn purgar_remove_antigos() {
        let db = db_temp();
        // Inserir ponto com timestamp muito antigo
        db.inserir("cpu_uso", 1000, 50.0).unwrap();
        let removidos = db.purgar_antigos(86400).unwrap();
        assert_eq!(removidos, 1);
        let pontos = db.consultar("cpu_uso", 86400 * 365).unwrap();
        assert_eq!(pontos.len(), 0);
    }

    #[test]
    fn ponto_historico_serializa() {
        let p = PontoHistorico { timestamp: 1700000000, valor: 65.3 };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("timestamp"));
        assert!(json.contains("65.3"));
    }
}
