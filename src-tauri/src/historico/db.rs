use rusqlite::{Connection, OptionalExtension, Result, params};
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
        // São várias gravações por segundo: em WAL + NORMAL o disco não é sincronizado
        // a cada uma (RN11). Queda de energia pode perder só os últimos pontos.
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            CREATE TABLE IF NOT EXISTS metricas (
                id        INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                tipo      TEXT NOT NULL,
                valor     REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_metricas_tipo_ts
                ON metricas (tipo, timestamp);
            -- Configurações do app (RN18). IF NOT EXISTS: um banco que já tem histórico ganha a
            -- tabela ao abrir, sem tocar nas métricas.
            CREATE TABLE IF NOT EXISTS configuracao (
                chave TEXT PRIMARY KEY,
                valor TEXT NOT NULL
            );",
        )?;
        // Registro da Limpeza (RN23b.4)
        conn.execute_batch(crate::limpeza::registro::TABELAS)?;
        // Registro das otimizações e do Liberar RAM (RN24a.7)
        conn.execute_batch(crate::otimizacoes::registro::TABELAS)?;
        // Medições de FPS do Benchmark (RN25)
        conn.execute_batch(crate::jogos::armazenamento::TABELAS)?;
        Ok(Db { conn })
    }

    /// Para os módulos que guardam suas tabelas no mesmo banco (Limpeza)
    pub(crate) fn conexao(&self) -> &Connection {
        &self.conn
    }

    pub fn ler_config(&self, chave: &str) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT valor FROM configuracao WHERE chave = ?1", params![chave], |l| l.get(0))
            .optional()
    }

    /// Grava todos os pares ou nenhum: meia configuração salva seria pior que nenhuma
    pub fn gravar_configs(&self, pares: &[(&str, String)]) -> Result<()> {
        let transacao = self.conn.unchecked_transaction()?;
        for (chave, valor) in pares {
            transacao.execute(
                "INSERT INTO configuracao (chave, valor) VALUES (?1, ?2)
                 ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor",
                params![chave, valor],
            )?;
        }
        transacao.commit()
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
    fn abrir_usa_wal_para_nao_sincronizar_a_cada_gravacao() {
        let caminho = std::env::temp_dir()
            .join(format!("otimizaai-teste-wal-{}.db", std::process::id()));
        let db = Db::abrir(&caminho).unwrap();
        let texto = |sql: &str| db.conn.query_row(sql, [], |l| l.get::<_, String>(0)).unwrap();
        let diario = texto("PRAGMA journal_mode");
        let sincronia: i64 = db.conn.query_row("PRAGMA synchronous", [], |l| l.get(0)).unwrap();
        drop(db);
        for sufixo in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{sufixo}", caminho.display()));
        }

        assert_eq!(diario, "wal");
        assert_eq!(sincronia, 1); // 1 = NORMAL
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

    // Arquivo real: cada `abrir` é como uma nova execução do app
    #[test]
    fn grava_em_arquivo_persiste_ao_reabrir_e_a_purga_vale_no_disco() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let pasta = std::env::temp_dir()
            .join(format!("otimizaai-teste-ciclo-{}-{nanos}", std::process::id()));
        let caminho = pasta.join("historico.db");
        let agora = (nanos / 1_000_000_000) as i64;
        let valores = |db: &Db, tipo: &str| -> Vec<(i64, f64)> {
            db.consultar(tipo, 86_400 * 3)
                .unwrap()
                .iter()
                .map(|p| (p.timestamp, p.valor))
                .collect()
        };

        let db = Db::abrir(&caminho).unwrap();
        db.inserir("cpu_uso", agora - 86_400 - 60, 10.0).unwrap();
        db.inserir("cpu_uso", agora - 30, 20.0).unwrap();
        db.inserir("ram_uso", agora - 30, 75.0).unwrap();
        drop(db);

        let db = Db::abrir(&caminho).unwrap();
        assert_eq!(valores(&db, "cpu_uso"), [(agora - 86_400 - 60, 10.0), (agora - 30, 20.0)]);
        assert_eq!(valores(&db, "ram_uso"), [(agora - 30, 75.0)]);
        assert_eq!(db.purgar_antigos(86_400).unwrap(), 1);
        drop(db);

        let db = Db::abrir(&caminho).unwrap();
        assert_eq!(valores(&db, "cpu_uso"), [(agora - 30, 20.0)]);
        assert_eq!(valores(&db, "ram_uso"), [(agora - 30, 75.0)]);
        drop(db);
        std::fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn ponto_historico_serializa() {
        let p = PontoHistorico { timestamp: 1700000000, valor: 65.3 };
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("timestamp"));
        assert!(json.contains("65.3"));
    }
}
