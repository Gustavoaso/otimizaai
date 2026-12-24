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

/// Resumo de uma hora cheia (fuso local) do histórico
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoraHistorico {
    pub hora: i64, // Unix timestamp (segundos) do início da hora
    pub media: f64,
    pub minimo: f64,
    pub maximo: f64,
    pub amostras: i64,
    pub incompleta: bool,
}

/// Tipos que a gravação escreve em `metricas` (lista fechada para o command de horas)
pub const TIPOS_HISTORICO: [&str; 8] = [
    "cpu_uso",
    "cpu_temp",
    "gpu_uso",
    "gpu_temp",
    "ram_uso",
    "disco_uso",
    "rede_down_mbps",
    "rede_up_mbps",
];

const JANELA_HORAS_SEGUNDOS: i64 = 24 * 3600;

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

    /// Últimas 24 h de um tipo resumidas por hora cheia local (RN28.8), agregadas no SQLite.
    /// `agora` entra como parâmetro para o teste fixar o relógio.
    pub fn consultar_horas(&self, tipo: &str, agora: i64) -> Result<Vec<HoraHistorico>> {
        if !TIPOS_HISTORICO.contains(&tipo) {
            return Err(rusqlite::Error::InvalidParameterName(format!("tipo de histórico desconhecido: {tipo}")));
        }
        let desde = agora - JANELA_HORAS_SEGUNDOS;
        // `deslocamento` = diferença entre o relógio local e o UTC naquele instante; a hora cheia
        // local começa em ts - ((ts + deslocamento) % 3600). PREMISSA: hora local do sistema.
        let mut stmt = self.conn.prepare(
            "SELECT hora, AVG(valor), MIN(valor), MAX(valor), COUNT(*) FROM (
                 SELECT valor,
                        timestamp - ((timestamp + (CAST(strftime('%s', timestamp, 'unixepoch', 'localtime') AS INTEGER) - timestamp)) % 3600) AS hora
                 FROM metricas
                 WHERE tipo = ?1 AND timestamp >= ?2 AND timestamp <= ?3
             )
             GROUP BY hora ORDER BY hora ASC",
        )?;
        stmt.query_map(params![tipo, desde, agora], |row| {
            let hora: i64 = row.get(0)?;
            let amostras: i64 = row.get(4)?;
            // 1 amostra por segundo; só conta o trecho da hora que cai dentro da janela
            let esperadas = ((hora + 3600).min(agora) - hora.max(desde)).max(1);
            Ok(HoraHistorico {
                hora,
                media: row.get(1)?,
                minimo: row.get(2)?,
                maximo: row.get(3)?,
                amostras,
                incompleta: amostras * 2 < esperadas,
            })
        })?
        .collect()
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

    // As horas esperadas não dependem do fuso da máquina: "agora" é sempre 30 min depois de uma hora
    // cheia LOCAL (o deslocamento vem do próprio SQLite, o mesmo que a consulta usa). Assim o fuso do
    // processo fica intacto em `tauri dev` e em produção. Os comentários "10:00", "12:30" valem em UTC.
    fn agora() -> i64 {
        let base = 1_800_000_000 - (1_800_000_000 % 86_400) + 12 * 3600;
        let local: i64 = db_temp()
            .conn
            .query_row("SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime') AS INTEGER)", [base], |l| l.get(0))
            .unwrap();
        let deslocamento = local - base;
        base - (base + deslocamento).rem_euclid(3600) + 1800
    }
    fn db_horas() -> Db {
        db_temp()
    }

    fn inserir_hora(db: &Db, tipo: &str, inicio: i64, quantas: i64, valor: impl Fn(i64) -> f64) {
        for i in 0..quantas {
            db.inserir(tipo, inicio + i, valor(i)).unwrap();
        }
    }

    #[test]
    fn horas_agrega_media_minimo_maximo_e_amostras_por_hora() {
        let db = db_horas();
        let h10 = agora() - 2 * 3600 - 1800; // 10:00
        inserir_hora(&db, "cpu_uso", h10, 3600, |i| match i {
            5 => 100.0,
            7 => 3.0,
            _ => 20.0,
        });
        inserir_hora(&db, "cpu_uso", h10 + 3600, 3600, |_| 40.0);
        inserir_hora(&db, "ram_uso", h10, 3600, |_| 90.0); // outro tipo não entra
        let horas = db.consultar_horas("cpu_uso", agora()).unwrap();
        assert_eq!(horas.len(), 2);
        assert_eq!(horas[0].hora, h10);
        assert_eq!(horas[0].amostras, 3600);
        assert_eq!(horas[0].maximo, 100.0);
        assert_eq!(horas[0].minimo, 3.0);
        assert!((horas[0].media - (3598.0 * 20.0 + 100.0 + 3.0) / 3600.0).abs() < 1e-9);
        assert!(!horas[0].incompleta);
        assert_eq!(horas[1].hora, h10 + 3600);
        assert_eq!(horas[1].media, 40.0);
        assert_eq!(horas[1].minimo, 40.0);
    }

    #[test]
    fn horas_marca_incompleta_abaixo_de_50_por_cento() {
        let db = db_horas();
        let h9 = agora() - 3 * 3600 - 1800; // 09:00
        inserir_hora(&db, "cpu_uso", h9, 1799, |_| 10.0); // 49,97%
        inserir_hora(&db, "cpu_uso", h9 + 3600, 1800, |_| 10.0); // exatamente 50%
        let horas = db.consultar_horas("cpu_uso", agora()).unwrap();
        assert!(horas[0].incompleta);
        assert!(!horas[1].incompleta);
    }

    #[test]
    fn horas_parcial_da_hora_atual_conta_so_o_trecho_decorrido() {
        let db = db_horas();
        let h12 = agora() - 1800; // 12:00; agora é 12:30, esperadas 1800
        inserir_hora(&db, "cpu_uso", h12, 900, |_| 10.0);
        let horas = db.consultar_horas("cpu_uso", agora()).unwrap();
        assert!(!horas[0].incompleta);
    }

    #[test]
    fn horas_deixa_de_fora_o_que_e_mais_velho_que_24_h() {
        let db = db_horas();
        db.inserir("cpu_uso", agora() - 24 * 3600 - 1, 99.0).unwrap();
        db.inserir("cpu_uso", agora() - 24 * 3600, 50.0).unwrap();
        let horas = db.consultar_horas("cpu_uso", agora()).unwrap();
        assert_eq!(horas.len(), 1);
        assert_eq!(horas[0].maximo, 50.0);
    }

    #[test]
    fn horas_banco_vazio_devolve_vazio() {
        assert!(db_horas().consultar_horas("cpu_uso", agora()).unwrap().is_empty());
    }

    #[test]
    fn horas_recusa_tipo_fora_da_lista() {
        let db = db_horas();
        let erro = db.consultar_horas("cpu_uso' OR '1'='1", agora()).unwrap_err();
        assert!(erro.to_string().contains("desconhecido"));
        assert!(db.consultar_horas("", agora()).is_err());
    }

    #[test]
    fn horas_tem_no_maximo_25_linhas_por_tipo() {
        let db = db_horas();
        // uma amostra por minuto nas 30 h anteriores
        for i in 0..(30 * 60) {
            db.inserir("cpu_uso", agora() - i * 60, 1.0).unwrap();
        }
        let horas = db.consultar_horas("cpu_uso", agora()).unwrap();
        assert_eq!(horas.len(), 25);
        assert!(horas.windows(2).all(|p| p[0].hora < p[1].hora));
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
