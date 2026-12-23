//! Registro das otimizações e dos fechamentos de RAM no SQLite (RN24a.7): o valor anterior é
//! gravado ANTES de aplicar (RN20) e tudo é guardado por 30 dias.

use crate::historico::db::Db;
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::Serialize;

// PREMISSA: 30 dias de registro (RN24a.7, D-044). Confirmar com: dono
pub const RETENCAO_SEGUNDOS: i64 = 30 * 86_400;

/// Chamado por `Db::abrir`. IF NOT EXISTS: bancos antigos ganham as tabelas ao abrir.
pub const TABELAS: &str = "
CREATE TABLE IF NOT EXISTS otimizacoes_lotes (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    criado_em    INTEGER NOT NULL,
    origem       TEXT NOT NULL,
    apps_antes   INTEGER,
    apps_depois  INTEGER
);
CREATE TABLE IF NOT EXISTS otimizacoes_registro (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    lote_id   INTEGER,
    criado_em INTEGER NOT NULL,
    tipo      TEXT NOT NULL,
    alvo      TEXT NOT NULL,
    anterior  TEXT NOT NULL,
    estado    TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_otimizacoes_registro_lote ON otimizacoes_registro (lote_id);
CREATE TABLE IF NOT EXISTS ram_fechamentos (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    criado_em   INTEGER NOT NULL,
    livre_antes INTEGER NOT NULL,
    livre_depois INTEGER
);
CREATE TABLE IF NOT EXISTS ram_fechamento_itens (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    fechamento_id INTEGER NOT NULL,
    pid           INTEGER NOT NULL,
    nome          TEXT NOT NULL,
    exe           TEXT,
    bytes         INTEGER NOT NULL,
    resultado     TEXT NOT NULL,
    motivo        TEXT,
    -- PREMISSA: coluna reaberto mantida sem uso (D-077) para não migrar o banco do usuário
    reaberto      INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_ram_itens_fechamento ON ram_fechamento_itens (fechamento_id);
-- Avançado (RN24b.4): momento do boot em que o item que só vale após reiniciar foi aplicado
CREATE TABLE IF NOT EXISTS otimizacoes_avancado (
    registro_id INTEGER PRIMARY KEY,
    boot_em     INTEGER NOT NULL
);
";

fn conexao(db: &Db) -> &Connection {
    db.conexao()
}

/// Lock curto do banco; sobrevive a pânico em outra thread (como no resto do app)
pub fn travar(m: &std::sync::Mutex<Db>) -> std::sync::MutexGuard<'_, Db> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoRegistro {
    Ajuste,
    Inicializacao,
    /// Item do Avançado (RN24b): valor anterior da máquina, desfeito só com administrador
    Avancado,
    /// DNS de um adaptador (RN24c.2): `alvo` é o GUID do adaptador, desfeito só com administrador
    Dns,
    /// Item do Modo mínimo (RN24d): `Start` e `DelayedAutoStart` anteriores dos serviços, desfeito só com administrador
    ModoMinimo,
}

impl TipoRegistro {
    fn texto(self) -> &'static str {
        match self {
            TipoRegistro::Ajuste => "ajuste",
            TipoRegistro::Inicializacao => "inicializacao",
            TipoRegistro::Avancado => "avancado",
            TipoRegistro::Dns => "dns",
            TipoRegistro::ModoMinimo => "modo_minimo",
        }
    }
    fn de_texto(t: &str) -> Option<Self> {
        match t {
            "ajuste" => Some(TipoRegistro::Ajuste),
            "inicializacao" => Some(TipoRegistro::Inicializacao),
            "avancado" => Some(TipoRegistro::Avancado),
            "dns" => Some(TipoRegistro::Dns),
            "modo_minimo" => Some(TipoRegistro::ModoMinimo),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoRegistro {
    /// Gravado, ainda não aplicado (ou interrompido no meio)
    Pendente,
    Aplicado,
    Falhou,
    Desfeito,
}

impl EstadoRegistro {
    fn texto(self) -> &'static str {
        match self {
            EstadoRegistro::Pendente => "pendente",
            EstadoRegistro::Aplicado => "aplicado",
            EstadoRegistro::Falhou => "falhou",
            EstadoRegistro::Desfeito => "desfeito",
        }
    }
    /// Texto desconhecido (banco de outra versão): `Falhou`, que nunca oferece Desfazer
    fn de_texto(t: &str) -> Self {
        match t {
            "pendente" => EstadoRegistro::Pendente,
            "aplicado" => EstadoRegistro::Aplicado,
            "desfeito" => EstadoRegistro::Desfeito,
            _ => EstadoRegistro::Falhou,
        }
    }
    /// Só o que foi (ou pode ter sido) aplicado tem o que desfazer
    pub fn desfazivel(self) -> bool {
        matches!(self, EstadoRegistro::Pendente | EstadoRegistro::Aplicado)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Registro {
    pub id: i64,
    pub lote_id: Option<i64>,
    pub criado_em: i64,
    pub tipo: TipoRegistro,
    /// Id do ajuste (enum) ou do app de inicialização
    pub alvo: String,
    /// JSON do valor anterior; a tela não precisa dele
    #[serde(skip)]
    pub anterior: String,
    pub estado: EstadoRegistro,
}

#[derive(Debug, Clone, Serialize)]
pub struct Lote {
    pub id: i64,
    pub criado_em: i64,
    pub origem: String,
    pub apps_antes: Option<u32>,
    pub apps_depois: Option<u32>,
    pub itens: Vec<Registro>,
    pub pode_desfazer: bool,
}

pub fn novo_lote(db: &Db, agora: i64, origem: &str) -> Result<i64> {
    conexao(db).execute("INSERT INTO otimizacoes_lotes (criado_em, origem) VALUES (?1, ?2)", params![agora, origem])?;
    Ok(conexao(db).last_insert_rowid())
}

pub fn gravar_contador(db: &Db, lote_id: i64, antes: Option<u32>, depois: Option<u32>) -> Result<()> {
    conexao(db).execute(
        "UPDATE otimizacoes_lotes SET apps_antes = ?2, apps_depois = ?3 WHERE id = ?1",
        params![lote_id, antes, depois],
    )?;
    Ok(())
}

/// Grava o valor anterior como `pendente`, antes de tocar no sistema
pub fn gravar(db: &Db, agora: i64, lote_id: Option<i64>, tipo: TipoRegistro, alvo: &str, anterior: &str) -> Result<i64> {
    conexao(db).execute(
        "INSERT INTO otimizacoes_registro (lote_id, criado_em, tipo, alvo, anterior, estado) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![lote_id, agora, tipo.texto(), alvo, anterior, EstadoRegistro::Pendente.texto()],
    )?;
    Ok(conexao(db).last_insert_rowid())
}

pub fn marcar(db: &Db, id: i64, estado: EstadoRegistro) -> Result<()> {
    conexao(db).execute("UPDATE otimizacoes_registro SET estado = ?2 WHERE id = ?1", params![id, estado.texto()])?;
    Ok(())
}

fn ler(l: &rusqlite::Row) -> Result<Option<Registro>> {
    let tipo: String = l.get(3)?;
    let estado: String = l.get(6)?;
    let (id, lote_id, criado_em, alvo, anterior) = (l.get(0)?, l.get(1)?, l.get(2)?, l.get(4)?, l.get(5)?);
    // Tipo desconhecido (banco de outra versão): o item some em vez de virar algo restaurável
    Ok(TipoRegistro::de_texto(&tipo).map(|tipo| Registro {
        id,
        lote_id,
        criado_em,
        tipo,
        alvo,
        anterior,
        estado: EstadoRegistro::de_texto(&estado),
    }))
}

const COLUNAS: &str = "id, lote_id, criado_em, tipo, alvo, anterior, estado";

pub fn buscar(db: &Db, id: i64) -> Result<Option<Registro>> {
    let r = conexao(db)
        .query_row(&format!("SELECT {COLUNAS} FROM otimizacoes_registro WHERE id = ?1"), params![id], ler)
        .optional()?;
    Ok(r.flatten())
}

pub fn do_lote(db: &Db, lote_id: i64) -> Result<Vec<Registro>> {
    let mut stmt =
        conexao(db).prepare(&format!("SELECT {COLUNAS} FROM otimizacoes_registro WHERE lote_id = ?1 ORDER BY id"))?;
    let linhas = stmt.query_map(params![lote_id], ler)?.collect::<Result<Vec<_>>>()?;
    Ok(linhas.into_iter().flatten().collect())
}

/// Registro mais recente ainda desfazível de um ajuste (para o botão Desfazer da lista)
pub fn ultimo_desfazivel(db: &Db, alvo: &str) -> Result<Option<Registro>> {
    ultimo_desfazivel_de(db, TipoRegistro::Ajuste, alvo)
}

/// Igual, para qualquer tipo (o Avançado usa o seu)
pub fn ultimo_desfazivel_de(db: &Db, tipo: TipoRegistro, alvo: &str) -> Result<Option<Registro>> {
    let r = conexao(db)
        .query_row(
            &format!(
                "SELECT {COLUNAS} FROM otimizacoes_registro
                 WHERE tipo = ?1 AND alvo = ?2 AND estado IN ('pendente', 'aplicado') ORDER BY id DESC LIMIT 1"
            ),
            params![tipo.texto(), alvo],
            ler,
        )
        .optional()?;
    Ok(r.flatten())
}

/// Todos os registros ainda desfazíveis de um alvo, do mais novo para o mais antigo (o Modo mínimo
/// restaura tudo o que o app mexeu no item, não só a última vez)
pub fn desfaziveis_de(db: &Db, tipo: TipoRegistro, alvo: &str) -> Result<Vec<Registro>> {
    let mut stmt = conexao(db).prepare(&format!(
        "SELECT {COLUNAS} FROM otimizacoes_registro
         WHERE tipo = ?1 AND alvo = ?2 AND estado IN ('pendente', 'aplicado') ORDER BY id DESC"
    ))?;
    let linhas = stmt.query_map(params![tipo.texto(), alvo], ler)?.collect::<Result<Vec<_>>>()?;
    Ok(linhas.into_iter().flatten().collect())
}

/// Guarda em que boot um item "vale após reiniciar" foi aplicado
pub fn gravar_boot(db: &Db, registro_id: i64, boot_em: i64) -> Result<()> {
    conexao(db).execute("INSERT OR REPLACE INTO otimizacoes_avancado (registro_id, boot_em) VALUES (?1, ?2)", params![registro_id, boot_em])?;
    Ok(())
}

pub fn boot_do_registro(db: &Db, registro_id: i64) -> Result<Option<i64>> {
    conexao(db).query_row("SELECT boot_em FROM otimizacoes_avancado WHERE registro_id = ?1", params![registro_id], |l| l.get(0)).optional()
}

/// Lotes e registros individuais dos últimos 30 dias, do mais novo para o mais antigo
pub fn historico(db: &Db, agora: i64) -> Result<Vec<Lote>> {
    let corte = agora - RETENCAO_SEGUNDOS;
    let mut stmt = conexao(db).prepare(
        "SELECT id, criado_em, origem, apps_antes, apps_depois FROM otimizacoes_lotes WHERE criado_em >= ?1 ORDER BY id DESC",
    )?;
    let lotes = stmt
        .query_map(params![corte], |l| {
            Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?, l.get::<_, String>(2)?, l.get::<_, Option<u32>>(3)?, l.get::<_, Option<u32>>(4)?))
        })?
        .collect::<Result<Vec<_>>>()?;
    let mut saida = Vec::new();
    for (id, criado_em, origem, apps_antes, apps_depois) in lotes {
        let itens = do_lote(db, id)?;
        // Lote em que nada mudou (tudo já estava assim) não vira linha do histórico
        if itens.is_empty() {
            continue;
        }
        saida.push(Lote {
            id,
            criado_em,
            origem,
            apps_antes,
            apps_depois,
            pode_desfazer: itens.iter().any(|i| i.estado.desfazivel()),
            itens,
        });
    }
    Ok(saida)
}

/// Apaga o registro com mais de 30 dias (e com ele o Desfazer: o texto da tela avisa)
pub fn purgar(db: &Db, agora: i64) -> Result<usize> {
    let corte = agora - RETENCAO_SEGUNDOS;
    let t = conexao(db).unchecked_transaction()?;
    let mut n = t.execute("DELETE FROM otimizacoes_registro WHERE criado_em < ?1", params![corte])?;
    n += t.execute(
        "DELETE FROM otimizacoes_lotes WHERE criado_em < ?1 AND id NOT IN (SELECT lote_id FROM otimizacoes_registro WHERE lote_id IS NOT NULL)",
        params![corte],
    )?;
    n += t.execute(
        "DELETE FROM ram_fechamento_itens WHERE fechamento_id IN (SELECT id FROM ram_fechamentos WHERE criado_em < ?1)",
        params![corte],
    )?;
    n += t.execute("DELETE FROM ram_fechamentos WHERE criado_em < ?1", params![corte])?;
    n += t.execute("DELETE FROM otimizacoes_avancado WHERE registro_id NOT IN (SELECT id FROM otimizacoes_registro)", [])?;
    t.commit()?;
    Ok(n)
}

/// Ao abrir o app: um fechamento interrompido não tem como saber o que aconteceu, então vira
/// `falhou`. Registro `pendente` continua desfazível (restaurar o anterior é inofensivo) e a lista
/// mostra o estado real lido do sistema, não o do registro.
pub fn ao_abrir(db: &Db, agora: i64) -> Result<()> {
    conexao(db).execute(
        "UPDATE ram_fechamento_itens SET resultado = 'falhou', motivo = 'O app foi fechado durante o fechamento' WHERE resultado = 'pendente'",
        [],
    )?;
    purgar(db, agora)?;
    Ok(())
}

// ---- Liberar RAM ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultadoProcesso {
    Fechado,
    AcessoNegado,
    JaEncerrado,
    Protegido,
    /// Qualquer outra falha; o motivo vai junto
    Falhou,
}

impl ResultadoProcesso {
    pub fn texto(self) -> &'static str {
        match self {
            ResultadoProcesso::Fechado => "fechado",
            ResultadoProcesso::AcessoNegado => "acesso_negado",
            ResultadoProcesso::JaEncerrado => "ja_encerrado",
            ResultadoProcesso::Protegido => "protegido",
            ResultadoProcesso::Falhou => "falhou",
        }
    }
    fn de_texto(t: &str) -> Self {
        match t {
            "fechado" => ResultadoProcesso::Fechado,
            "acesso_negado" => ResultadoProcesso::AcessoNegado,
            "ja_encerrado" => ResultadoProcesso::JaEncerrado,
            "protegido" => ResultadoProcesso::Protegido,
            _ => ResultadoProcesso::Falhou,
        }
    }
}

pub struct NovoFechado<'a> {
    pub pid: u32,
    pub nome: &'a str,
    pub exe: Option<&'a str>,
    pub bytes: u64,
}

/// Grava o fechamento e os itens como `pendente`, antes do primeiro `kill`
pub fn iniciar_fechamento(db: &Db, agora: i64, livre_antes: u64, itens: &[NovoFechado]) -> Result<(i64, Vec<i64>)> {
    let t = conexao(db).unchecked_transaction()?;
    t.execute("INSERT INTO ram_fechamentos (criado_em, livre_antes) VALUES (?1, ?2)", params![agora, livre_antes as i64])?;
    let id = t.last_insert_rowid();
    let mut ids = Vec::with_capacity(itens.len());
    for i in itens {
        t.execute(
            "INSERT INTO ram_fechamento_itens (fechamento_id, pid, nome, exe, bytes, resultado) VALUES (?1, ?2, ?3, ?4, ?5, 'pendente')",
            params![id, i.pid, i.nome, i.exe, i.bytes as i64],
        )?;
        ids.push(t.last_insert_rowid());
    }
    t.commit()?;
    Ok((id, ids))
}

pub fn marcar_item_fechado(db: &Db, item_id: i64, r: ResultadoProcesso, motivo: Option<&str>) -> Result<()> {
    conexao(db).execute(
        "UPDATE ram_fechamento_itens SET resultado = ?2, motivo = ?3 WHERE id = ?1",
        params![item_id, r.texto(), motivo],
    )?;
    Ok(())
}

pub fn concluir_fechamento(db: &Db, id: i64, livre_depois: Option<u64>) -> Result<()> {
    conexao(db).execute(
        "UPDATE ram_fechamentos SET livre_depois = ?2 WHERE id = ?1",
        params![id, livre_depois.map(|v| v as i64)],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemFechado {
    pub id: i64,
    pub pid: u32,
    pub nome: String,
    pub exe: Option<String>,
    pub bytes: u64,
    pub resultado: ResultadoProcesso,
    pub motivo: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fechamento {
    pub id: i64,
    pub criado_em: i64,
    pub livre_antes: u64,
    pub livre_depois: Option<u64>,
    pub itens: Vec<ItemFechado>,
}

fn ler_item(l: &rusqlite::Row) -> Result<ItemFechado> {
    let resultado: String = l.get(5)?;
    Ok(ItemFechado {
        id: l.get(0)?,
        pid: l.get(1)?,
        nome: l.get(2)?,
        exe: l.get(3)?,
        bytes: l.get::<_, i64>(4)?.max(0) as u64,
        resultado: ResultadoProcesso::de_texto(&resultado),
        motivo: l.get(6)?,
    })
}

const COLUNAS_ITEM: &str = "id, pid, nome, exe, bytes, resultado, motivo";

pub fn itens_do_fechamento(db: &Db, fechamento_id: i64) -> Result<Vec<ItemFechado>> {
    let mut stmt = conexao(db)
        .prepare(&format!("SELECT {COLUNAS_ITEM} FROM ram_fechamento_itens WHERE fechamento_id = ?1 ORDER BY bytes DESC, id"))?;
    stmt.query_map(params![fechamento_id], ler_item)?.collect()
}

/// Fechamentos dos últimos 30 dias, do mais novo para o mais antigo
pub fn historico_fechamentos(db: &Db, agora: i64) -> Result<Vec<Fechamento>> {
    let corte = agora - RETENCAO_SEGUNDOS;
    let mut stmt = conexao(db)
        .prepare("SELECT id, criado_em, livre_antes, livre_depois FROM ram_fechamentos WHERE criado_em >= ?1 ORDER BY id DESC")?;
    let linhas = stmt
        .query_map(params![corte], |l| {
            Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?, l.get::<_, i64>(2)?, l.get::<_, Option<i64>>(3)?))
        })?
        .collect::<Result<Vec<_>>>()?;
    linhas
        .into_iter()
        .map(|(id, criado_em, antes, depois)| {
            Ok(Fechamento {
                id,
                criado_em,
                livre_antes: antes.max(0) as u64,
                livre_depois: depois.map(|d| d.max(0) as u64),
                itens: itens_do_fechamento(db, id)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    #[test]
    fn grava_o_valor_anterior_como_pendente_e_marca_depois() {
        let db = db();
        let id = gravar(&db, 100, None, TipoRegistro::Ajuste, "game_dvr", "[{\"Numero\":1}]").unwrap();
        let r = buscar(&db, id).unwrap().unwrap();
        assert_eq!(r.estado, EstadoRegistro::Pendente);
        assert_eq!(r.anterior, "[{\"Numero\":1}]");
        marcar(&db, id, EstadoRegistro::Aplicado).unwrap();
        assert_eq!(buscar(&db, id).unwrap().unwrap().estado, EstadoRegistro::Aplicado);
        assert!(buscar(&db, id + 99).unwrap().is_none());
    }

    #[test]
    fn so_pendente_e_aplicado_sao_desfazives() {
        assert!(EstadoRegistro::Pendente.desfazivel());
        assert!(EstadoRegistro::Aplicado.desfazivel());
        assert!(!EstadoRegistro::Falhou.desfazivel());
        assert!(!EstadoRegistro::Desfeito.desfazivel());
    }

    #[test]
    fn ultimo_desfazivel_ignora_desfeitos_e_outros_alvos() {
        let db = db();
        let a = gravar(&db, 1, None, TipoRegistro::Ajuste, "dicas", "[]").unwrap();
        let b = gravar(&db, 2, None, TipoRegistro::Ajuste, "dicas", "[]").unwrap();
        gravar(&db, 3, None, TipoRegistro::Ajuste, "game_dvr", "[]").unwrap();
        assert_eq!(ultimo_desfazivel(&db, "dicas").unwrap().unwrap().id, b);
        marcar(&db, b, EstadoRegistro::Desfeito).unwrap();
        assert_eq!(ultimo_desfazivel(&db, "dicas").unwrap().unwrap().id, a);
        marcar(&db, a, EstadoRegistro::Falhou).unwrap();
        assert!(ultimo_desfazivel(&db, "dicas").unwrap().is_none());
    }

    #[test]
    fn desfaziveis_de_traz_todos_do_alvo_do_mais_novo_ao_mais_antigo() {
        let db = db();
        let a = gravar(&db, 1, None, TipoRegistro::ModoMinimo, "xbox", "[]").unwrap();
        let b = gravar(&db, 2, None, TipoRegistro::ModoMinimo, "xbox", "[]").unwrap();
        let c = gravar(&db, 3, None, TipoRegistro::ModoMinimo, "xbox", "[]").unwrap();
        gravar(&db, 4, None, TipoRegistro::ModoMinimo, "fax", "[]").unwrap();
        gravar(&db, 5, None, TipoRegistro::Ajuste, "xbox", "[]").unwrap();
        marcar(&db, a, EstadoRegistro::Aplicado).unwrap();
        marcar(&db, b, EstadoRegistro::Falhou).unwrap();
        let ids: Vec<i64> = desfaziveis_de(&db, TipoRegistro::ModoMinimo, "xbox").unwrap().iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![c, a]);
        marcar(&db, c, EstadoRegistro::Desfeito).unwrap();
        marcar(&db, a, EstadoRegistro::Desfeito).unwrap();
        assert!(desfaziveis_de(&db, TipoRegistro::ModoMinimo, "xbox").unwrap().is_empty());
    }

    #[test]
    fn lote_junta_os_registros_na_ordem() {
        let db = db();
        let lote = novo_lote(&db, 10, "inicializacao").unwrap();
        let a = gravar(&db, 10, Some(lote), TipoRegistro::Inicializacao, "A", "true").unwrap();
        let b = gravar(&db, 10, Some(lote), TipoRegistro::Inicializacao, "B", "true").unwrap();
        gravar(&db, 10, None, TipoRegistro::Ajuste, "dicas", "[]").unwrap();
        gravar_contador(&db, lote, Some(14), Some(12)).unwrap();
        let itens = do_lote(&db, lote).unwrap();
        assert_eq!(itens.iter().map(|i| i.id).collect::<Vec<_>>(), vec![a, b]);
        let h = historico(&db, 20).unwrap();
        assert_eq!((h[0].apps_antes, h[0].apps_depois), (Some(14), Some(12)));
        assert!(h[0].pode_desfazer);
    }

    #[test]
    fn purgar_apaga_o_que_passou_de_30_dias_e_guarda_o_resto() {
        let db = db();
        let agora = 10_000_000;
        let velho_lote = novo_lote(&db, agora - RETENCAO_SEGUNDOS - 1, "x").unwrap();
        let velho = gravar(&db, agora - RETENCAO_SEGUNDOS - 1, Some(velho_lote), TipoRegistro::Ajuste, "dicas", "[]").unwrap();
        let novo = gravar(&db, agora, None, TipoRegistro::Ajuste, "dicas", "[]").unwrap();
        let (f_velho, _) = iniciar_fechamento(&db, agora - RETENCAO_SEGUNDOS - 1, 5, &[NovoFechado { pid: 1, nome: "a", exe: None, bytes: 1 }]).unwrap();
        let (f_novo, _) = iniciar_fechamento(&db, agora, 5, &[NovoFechado { pid: 2, nome: "b", exe: None, bytes: 1 }]).unwrap();
        assert!(purgar(&db, agora).unwrap() >= 4);
        assert!(buscar(&db, velho).unwrap().is_none());
        assert!(buscar(&db, novo).unwrap().is_some());
        assert!(do_lote(&db, velho_lote).unwrap().is_empty());
        assert!(historico(&db, agora).unwrap().is_empty());
        let vazio = novo_lote(&db, agora, "x").unwrap();
        assert!(do_lote(&db, vazio).unwrap().is_empty() && historico(&db, agora).unwrap().is_empty(), "lote sem itens não aparece");
        assert!(itens_do_fechamento(&db, f_velho).unwrap().is_empty());
        assert_eq!(itens_do_fechamento(&db, f_novo).unwrap().len(), 1);
        assert_eq!(historico_fechamentos(&db, agora).unwrap().len(), 1);
    }

    #[test]
    fn fechamento_interrompido_vira_falhou_ao_abrir() {
        let db = db();
        let (f, ids) = iniciar_fechamento(&db, 5, 100, &[NovoFechado { pid: 7, nome: "x", exe: Some("/x"), bytes: 9 }]).unwrap();
        assert_eq!(ids.len(), 1);
        ao_abrir(&db, 6).unwrap();
        let itens = itens_do_fechamento(&db, f).unwrap();
        assert_eq!(itens[0].resultado, ResultadoProcesso::Falhou);
        assert!(itens[0].motivo.is_some());
    }

    #[test]
    fn marcar_fechado_persiste() {
        let db = db();
        let (f, ids) = iniciar_fechamento(&db, 5, 100, &[NovoFechado { pid: 7, nome: "x", exe: Some("/x"), bytes: 9 }]).unwrap();
        marcar_item_fechado(&db, ids[0], ResultadoProcesso::Fechado, None).unwrap();
        let i = &itens_do_fechamento(&db, f).unwrap()[0];
        assert_eq!(i.resultado, ResultadoProcesso::Fechado);
    }
}
