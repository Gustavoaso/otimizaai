//! Registro da limpeza no SQLite (RN23b.4): gravado ANTES de apagar, guardado por 30 dias.

use super::tipos::{Categoria, EstadoItem, TipoItem};
use crate::historico::db::Db;
use rusqlite::{Connection, Result, params};
use serde::Serialize;
use std::path::Path;

// PREMISSA: 30 dias de registro (RN23b.4). Confirmar com: dono
pub const RETENCAO_SEGUNDOS: i64 = 30 * 86_400;

/// Chamado por `Db::abrir`. IF NOT EXISTS: bancos antigos ganham as tabelas ao abrir.
pub const TABELAS: &str = "
CREATE TABLE IF NOT EXISTS limpezas (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    criada_em INTEGER NOT NULL,
    tipo      TEXT NOT NULL,
    estado    TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS limpeza_itens (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    limpeza_id        INTEGER NOT NULL,
    caminho           TEXT NOT NULL,
    tipo              TEXT NOT NULL,
    bytes             INTEGER NOT NULL,
    modificado_em     INTEGER NOT NULL,
    categoria         TEXT NOT NULL,
    estado            TEXT NOT NULL,
    referencia_lixeira TEXT,
    motivo            TEXT
);
CREATE INDEX IF NOT EXISTS idx_limpeza_itens_limpeza ON limpeza_itens (limpeza_id);
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoLimpeza {
    /// Move para a lixeira
    Limpeza,
    ApagarDeVez,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoLimpeza {
    EmAndamento,
    Concluida,
    /// Nenhum item continua na lixeira
    Desfeita,
}

impl TipoLimpeza {
    fn texto(self) -> &'static str {
        match self {
            TipoLimpeza::Limpeza => "limpeza",
            TipoLimpeza::ApagarDeVez => "apagar_de_vez",
        }
    }
    fn de_texto(t: &str) -> Self {
        if t == "apagar_de_vez" { TipoLimpeza::ApagarDeVez } else { TipoLimpeza::Limpeza }
    }
}

impl EstadoLimpeza {
    fn texto(self) -> &'static str {
        match self {
            EstadoLimpeza::EmAndamento => "em_andamento",
            EstadoLimpeza::Concluida => "concluida",
            EstadoLimpeza::Desfeita => "desfeita",
        }
    }
    fn de_texto(t: &str) -> Self {
        match t {
            "concluida" => EstadoLimpeza::Concluida,
            "desfeita" => EstadoLimpeza::Desfeita,
            _ => EstadoLimpeza::EmAndamento,
        }
    }
}

pub struct NovoItem<'a> {
    pub caminho: &'a str,
    pub tipo: TipoItem,
    pub bytes: u64,
    pub modificado_em: i64,
    pub categoria: Categoria,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemRegistro {
    pub id: i64,
    pub caminho: String,
    pub tipo: TipoItem,
    pub bytes: u64,
    pub modificado_em: i64,
    pub categoria: Categoria,
    pub estado: EstadoItem,
    #[serde(skip)]
    pub referencia_lixeira: Option<String>,
    pub motivo: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegistroLimpeza {
    pub id: i64,
    pub criada_em: i64,
    pub tipo: TipoLimpeza,
    pub estado: EstadoLimpeza,
    pub itens: Vec<ItemRegistro>,
    /// Bytes dos itens que continuam na lixeira
    pub bytes_na_lixeira: u64,
    pub pode_desfazer: bool,
}

fn conexao(db: &Db) -> &Connection {
    db.conexao()
}

/// Cria a limpeza e todos os itens como `pendente`, numa transação: ou grava tudo ou nada
pub fn iniciar(db: &Db, agora: i64, tipo: TipoLimpeza, itens: &[NovoItem]) -> Result<(i64, Vec<i64>)> {
    let transacao = conexao(db).unchecked_transaction()?;
    transacao.execute(
        "INSERT INTO limpezas (criada_em, tipo, estado) VALUES (?1, ?2, ?3)",
        params![agora, tipo.texto(), EstadoLimpeza::EmAndamento.texto()],
    )?;
    let limpeza_id = transacao.last_insert_rowid();
    let mut ids = Vec::with_capacity(itens.len());
    for i in itens {
        transacao.execute(
            "INSERT INTO limpeza_itens (limpeza_id, caminho, tipo, bytes, modificado_em, categoria, estado)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                limpeza_id,
                i.caminho,
                i.tipo.texto(),
                i.bytes as i64,
                i.modificado_em,
                i.categoria.texto(),
                EstadoItem::Pendente.texto()
            ],
        )?;
        ids.push(transacao.last_insert_rowid());
    }
    transacao.commit()?;
    Ok((limpeza_id, ids))
}

pub fn marcar_item(db: &Db, item_id: i64, estado: EstadoItem, referencia: Option<&str>, motivo: Option<&str>) -> Result<()> {
    conexao(db).execute(
        "UPDATE limpeza_itens SET estado = ?2, referencia_lixeira = COALESCE(?3, referencia_lixeira), motivo = ?4 WHERE id = ?1",
        params![item_id, estado.texto(), referencia, motivo],
    )?;
    Ok(())
}

pub fn marcar_limpeza(db: &Db, limpeza_id: i64, estado: EstadoLimpeza) -> Result<()> {
    conexao(db).execute("UPDATE limpezas SET estado = ?2 WHERE id = ?1", params![limpeza_id, estado.texto()])?;
    Ok(())
}

fn ler_item(l: &rusqlite::Row) -> Result<ItemRegistro> {
    let categoria: String = l.get(5)?;
    let estado: String = l.get(6)?;
    Ok(ItemRegistro {
        id: l.get(0)?,
        caminho: l.get(1)?,
        tipo: TipoItem::de_texto(&l.get::<_, String>(2)?),
        bytes: l.get::<_, i64>(3)?.max(0) as u64,
        modificado_em: l.get(4)?,
        // Texto desconhecido (banco de outra versão): trata como o mais restrito, nunca como restaurável
        categoria: Categoria::de_texto(&categoria).unwrap_or(Categoria::CachePorApp),
        estado: EstadoItem::de_texto(&estado).unwrap_or(EstadoItem::Indisponivel),
        referencia_lixeira: l.get(7)?,
        motivo: l.get(8)?,
    })
}

pub fn itens_da_limpeza(db: &Db, limpeza_id: i64) -> Result<Vec<ItemRegistro>> {
    let mut stmt = conexao(db).prepare(
        "SELECT id, caminho, tipo, bytes, modificado_em, categoria, estado, referencia_lixeira, motivo
         FROM limpeza_itens WHERE limpeza_id = ?1 ORDER BY id",
    )?;
    stmt.query_map(params![limpeza_id], ler_item)?.collect()
}

fn montar(db: &Db, id: i64, criada_em: i64, tipo: &str, estado: &str) -> Result<RegistroLimpeza> {
    let itens = itens_da_limpeza(db, id)?;
    let na_lixeira = itens.iter().filter(|i| i.estado == EstadoItem::NaLixeira);
    Ok(RegistroLimpeza {
        id,
        criada_em,
        tipo: TipoLimpeza::de_texto(tipo),
        estado: EstadoLimpeza::de_texto(estado),
        bytes_na_lixeira: na_lixeira.clone().map(|i| i.bytes).sum(),
        pode_desfazer: na_lixeira.count() > 0,
        itens,
    })
}

pub fn limpeza(db: &Db, id: i64) -> Result<Option<RegistroLimpeza>> {
    let linha = conexao(db).query_row(
        "SELECT criada_em, tipo, estado FROM limpezas WHERE id = ?1",
        params![id],
        |l| Ok((l.get::<_, i64>(0)?, l.get::<_, String>(1)?, l.get::<_, String>(2)?)),
    );
    match linha {
        Ok((criada_em, tipo, estado)) => Ok(Some(montar(db, id, criada_em, &tipo, &estado)?)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Limpezas dos últimos 30 dias, a mais recente primeiro
pub fn historico(db: &Db, agora: i64) -> Result<Vec<RegistroLimpeza>> {
    let mut stmt = conexao(db).prepare(
        "SELECT id, criada_em, tipo, estado FROM limpezas WHERE criada_em >= ?1 ORDER BY criada_em DESC, id DESC",
    )?;
    let linhas: Vec<(i64, i64, String, String)> = stmt
        .query_map(params![agora - RETENCAO_SEGUNDOS], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_>>()?;
    linhas.into_iter().map(|(id, criada, tipo, estado)| montar(db, id, criada, &tipo, &estado)).collect()
}

/// Apaga o registro com mais de 30 dias
pub fn purgar(db: &Db, agora: i64) -> Result<usize> {
    let corte = agora - RETENCAO_SEGUNDOS;
    let transacao = conexao(db).unchecked_transaction()?;
    transacao.execute(
        "DELETE FROM limpeza_itens WHERE limpeza_id IN (SELECT id FROM limpezas WHERE criada_em < ?1)",
        params![corte],
    )?;
    let n = transacao.execute("DELETE FROM limpezas WHERE criada_em < ?1", params![corte])?;
    transacao.commit()?;
    Ok(n)
}

fn existe(caminho: &str) -> bool {
    std::fs::symlink_metadata(Path::new(caminho)).is_ok()
}

/// Ao abrir o app: itens `pendente` de uma limpeza interrompida deixam de ser pendentes.
/// Ainda no lugar: `pulado` (nada aconteceu). Sumiu: pode ter ido para a lixeira sem registro, então
/// `indisponivel` (o Desfazer não consegue achá-lo), e o motivo manda conferir a lixeira.
/// Devolve quantos itens foram reconciliados.
pub fn reconciliar(db: &Db) -> Result<usize> {
    let mut stmt = conexao(db).prepare(
        "SELECT i.id, i.caminho, i.categoria, l.tipo, l.id FROM limpeza_itens i
         JOIN limpezas l ON l.id = i.limpeza_id WHERE i.estado = 'pendente'",
    )?;
    let pendentes: Vec<(i64, String, String, String, i64)> = stmt
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))?
        .collect::<Result<_>>()?;
    drop(stmt);
    for (id, caminho, categoria, tipo, _) in &pendentes {
        let lixeira_do_sistema = categoria == Categoria::LixeiraSistema.texto();
        let (estado, motivo) = if lixeira_do_sistema || existe(caminho) {
            (EstadoItem::Pulado, "A limpeza foi interrompida antes de chegar neste item.")
        } else if TipoLimpeza::de_texto(tipo) == TipoLimpeza::ApagarDeVez {
            (EstadoItem::ApagadoDeVez, "A limpeza foi interrompida; o item já não existe.")
        } else {
            (EstadoItem::Indisponivel, "A limpeza foi interrompida; confira a lixeira do sistema.")
        };
        marcar_item(db, *id, estado, None, Some(motivo))?;
    }
    conexao(db).execute("UPDATE limpezas SET estado = 'concluida' WHERE estado = 'em_andamento'", [])?;
    Ok(pendentes.len())
}

/// Reconcilia e purga ao abrir o app
pub fn ao_abrir(db: &Db, agora: i64) -> Result<()> {
    reconciliar(db)?;
    purgar(db, agora)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpeza::regras::teste::Pasta;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    fn item(caminho: &str) -> NovoItem<'_> {
        NovoItem { caminho, tipo: TipoItem::Arquivo, bytes: 100, modificado_em: 5, categoria: Categoria::Logs }
    }

    #[test]
    fn iniciar_grava_tudo_como_pendente() {
        let db = db();
        let (id, itens) = iniciar(&db, 1000, TipoLimpeza::Limpeza, &[item("/a"), item("/b")]).unwrap();
        assert_eq!(itens.len(), 2);
        let r = limpeza(&db, id).unwrap().unwrap();
        assert_eq!(r.estado, EstadoLimpeza::EmAndamento);
        assert!(r.itens.iter().all(|i| i.estado == EstadoItem::Pendente));
        assert!(!r.pode_desfazer, "pendente ainda não é desfazível");
    }

    #[test]
    fn marcar_item_guarda_estado_referencia_e_motivo() {
        let db = db();
        let (id, itens) = iniciar(&db, 1000, TipoLimpeza::Limpeza, &[item("/a")]).unwrap();
        marcar_item(&db, itens[0], EstadoItem::NaLixeira, Some("ref-1"), None).unwrap();
        // Estado novo sem referência não apaga a que já existia
        marcar_item(&db, itens[0], EstadoItem::NaLixeira, None, Some("aviso")).unwrap();
        let i = &limpeza(&db, id).unwrap().unwrap().itens[0];
        assert_eq!(i.referencia_lixeira.as_deref(), Some("ref-1"));
        assert_eq!(i.motivo.as_deref(), Some("aviso"));
        assert!(limpeza(&db, id).unwrap().unwrap().pode_desfazer);
    }

    #[test]
    fn historico_so_dos_ultimos_30_dias_e_a_mais_nova_primeiro() {
        let db = db();
        let agora = 10_000_000;
        iniciar(&db, agora - RETENCAO_SEGUNDOS - 1, TipoLimpeza::Limpeza, &[item("/velha")]).unwrap();
        iniciar(&db, agora - RETENCAO_SEGUNDOS, TipoLimpeza::Limpeza, &[item("/limite")]).unwrap();
        iniciar(&db, agora - 10, TipoLimpeza::ApagarDeVez, &[item("/nova")]).unwrap();
        let h = historico(&db, agora).unwrap();
        let caminhos: Vec<_> = h.iter().map(|r| r.itens[0].caminho.as_str()).collect();
        assert_eq!(caminhos, ["/nova", "/limite"]);
        assert_eq!(h[0].tipo, TipoLimpeza::ApagarDeVez);
    }

    #[test]
    fn purgar_apaga_limpezas_e_itens_com_mais_de_30_dias() {
        let db = db();
        let agora = 10_000_000;
        let (velha, _) = iniciar(&db, agora - RETENCAO_SEGUNDOS - 1, TipoLimpeza::Limpeza, &[item("/v")]).unwrap();
        let (nova, _) = iniciar(&db, agora, TipoLimpeza::Limpeza, &[item("/n")]).unwrap();
        assert_eq!(purgar(&db, agora).unwrap(), 1);
        assert!(limpeza(&db, velha).unwrap().is_none());
        assert!(itens_da_limpeza(&db, velha).unwrap().is_empty());
        assert_eq!(itens_da_limpeza(&db, nova).unwrap().len(), 1);
    }

    #[test]
    fn reconciliar_pendente_ainda_no_lugar_vira_pulado_e_sumido_vira_indisponivel() {
        let p = Pasta::nova("registro-reconciliar");
        let presente = p.arquivo("presente.txt", 1);
        let presente = presente.to_string_lossy().into_owned();
        let sumido = p.0.join("sumido.txt").to_string_lossy().into_owned();
        let db = db();
        let (id, _) = iniciar(&db, 1, TipoLimpeza::Limpeza, &[item(&presente), item(&sumido)]).unwrap();
        assert_eq!(reconciliar(&db).unwrap(), 2);
        let r = limpeza(&db, id).unwrap().unwrap();
        assert_eq!(r.itens[0].estado, EstadoItem::Pulado);
        assert_eq!(r.itens[1].estado, EstadoItem::Indisponivel);
        assert!(r.itens[1].motivo.as_deref().unwrap().contains("lixeira"));
        assert_eq!(r.estado, EstadoLimpeza::Concluida, "a limpeza interrompida deixa de estar em andamento");
        assert_eq!(reconciliar(&db).unwrap(), 0, "rodar de novo não muda nada");
    }

    #[test]
    fn reconciliar_nao_mexe_em_item_ja_resolvido() {
        let db = db();
        let (_, itens) = iniciar(&db, 1, TipoLimpeza::Limpeza, &[item("/x")]).unwrap();
        marcar_item(&db, itens[0], EstadoItem::NaLixeira, Some("r"), None).unwrap();
        assert_eq!(reconciliar(&db).unwrap(), 0);
        assert_eq!(itens_da_limpeza(&db, 1).unwrap()[0].estado, EstadoItem::NaLixeira);
    }

    #[test]
    fn json_do_registro_nao_expoe_a_referencia_da_lixeira() {
        let db = db();
        let (id, itens) = iniciar(&db, 1, TipoLimpeza::Limpeza, &[item("/x")]).unwrap();
        marcar_item(&db, itens[0], EstadoItem::NaLixeira, Some("segredo"), None).unwrap();
        let json = serde_json::to_string(&limpeza(&db, id).unwrap().unwrap()).unwrap();
        assert!(!json.contains("segredo"));
        assert!(json.contains("\"estado\":\"na_lixeira\""));
    }
}
