//! Medições de FPS no SQLite local (RN25): antes × depois, por jogo, com a faixa estimada do
//! "Vai rodar?" guardada junto para calcular o erro da estimativa (RN26). Nada sai da máquina.

use super::medicao::Estatisticas;
use super::tipos::MedicaoPropria;
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::Serialize;

/// Chamado por `Db::abrir`. IF NOT EXISTS: bancos antigos ganham a tabela ao abrir
pub const TABELAS: &str = "
CREATE TABLE IF NOT EXISTS medicoes_fps (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    jogo_id       TEXT NOT NULL,
    momento       TEXT NOT NULL,
    criado_em     INTEGER NOT NULL,
    duracao_s     INTEGER NOT NULL,
    quadros       INTEGER NOT NULL,
    media_fps     REAL NOT NULL,
    low1_fps      REAL NOT NULL,
    frame_time_ms REAL NOT NULL,
    serie_ms      TEXT NOT NULL,
    faixa_min     INTEGER,
    faixa_max     INTEGER
);
CREATE INDEX IF NOT EXISTS idx_medicoes_fps_jogo ON medicoes_fps (jogo_id, criado_em);
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Momento {
    Antes,
    Depois,
}

impl Momento {
    fn texto(self) -> &'static str {
        match self {
            Momento::Antes => "antes",
            Momento::Depois => "depois",
        }
    }
    /// A tela manda "antes" ou "depois"; qualquer outra coisa é recusada
    pub fn de_texto(t: &str) -> Option<Self> {
        match t {
            "antes" => Some(Momento::Antes),
            "depois" => Some(Momento::Depois),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Medicao {
    pub jogo_id: String,
    pub momento: Momento,
    pub criado_em: i64,
    pub duracao_s: u32,
    pub quadros: u32,
    pub media_fps: f64,
    pub low1_fps: f64,
    pub frame_time_ms: f64,
    pub serie_ms: Vec<f64>,
    /// Faixa estimada pelo "Vai rodar?" na hora da medição; só jogo da lista curada
    pub faixa_min: Option<u32>,
    pub faixa_max: Option<u32>,
}

impl Medicao {
    pub fn nova(jogo_id: &str, momento: Momento, criado_em: i64, duracao_s: u32, e: &Estatisticas, faixa: Option<(u32, u32)>) -> Self {
        Medicao {
            jogo_id: jogo_id.into(),
            momento,
            criado_em,
            duracao_s,
            quadros: e.quadros,
            media_fps: e.media_fps,
            low1_fps: e.low1_fps,
            frame_time_ms: e.frame_time_ms,
            serie_ms: e.serie_ms.clone(),
            faixa_min: faixa.map(|f| f.0),
            faixa_max: faixa.map(|f| f.1),
        }
    }
}

pub fn gravar(conn: &Connection, m: &Medicao) -> Result<()> {
    let serie = serde_json::to_string(&m.serie_ms).unwrap_or_else(|_| "[]".into());
    conn.execute(
        "INSERT INTO medicoes_fps (jogo_id, momento, criado_em, duracao_s, quadros, media_fps, low1_fps, frame_time_ms, serie_ms, faixa_min, faixa_max)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![m.jogo_id, m.momento.texto(), m.criado_em, m.duracao_s, m.quadros, m.media_fps, m.low1_fps, m.frame_time_ms, serie, m.faixa_min, m.faixa_max],
    )?;
    Ok(())
}

const COLUNAS: &str = "jogo_id, momento, criado_em, duracao_s, quadros, media_fps, low1_fps, frame_time_ms, serie_ms, faixa_min, faixa_max";

fn de_linha(l: &rusqlite::Row) -> Result<Medicao> {
    let momento: String = l.get(1)?;
    let serie: String = l.get(8)?;
    Ok(Medicao {
        jogo_id: l.get(0)?,
        momento: Momento::de_texto(&momento).unwrap_or(Momento::Antes),
        criado_em: l.get(2)?,
        duracao_s: l.get(3)?,
        quadros: l.get(4)?,
        media_fps: l.get(5)?,
        low1_fps: l.get(6)?,
        frame_time_ms: l.get(7)?,
        serie_ms: serde_json::from_str(&serie).unwrap_or_default(),
        faixa_min: l.get(9)?,
        faixa_max: l.get(10)?,
    })
}

/// Medição mais recente do jogo, de qualquer momento
pub fn ultima_do_jogo(conn: &Connection, jogo_id: &str) -> Result<Option<Medicao>> {
    conn.query_row(
        &format!("SELECT {COLUNAS} FROM medicoes_fps WHERE jogo_id = ?1 ORDER BY criado_em DESC, id DESC LIMIT 1"),
        params![jogo_id],
        de_linha,
    )
    .optional()
}

fn ultima_do_momento(conn: &Connection, jogo_id: &str, momento: Momento) -> Result<Option<Medicao>> {
    conn.query_row(
        &format!("SELECT {COLUNAS} FROM medicoes_fps WHERE jogo_id = ?1 AND momento = ?2 ORDER BY criado_em DESC, id DESC LIMIT 1"),
        params![jogo_id, momento.texto()],
        de_linha,
    )
    .optional()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AntesDepois {
    pub antes: Medicao,
    /// Só vale um "depois" feito depois do "antes" mais recente
    pub depois: Option<Medicao>,
}

pub fn antes_depois(conn: &Connection, jogo_id: &str) -> Result<Option<AntesDepois>> {
    let Some(antes) = ultima_do_momento(conn, jogo_id, Momento::Antes)? else { return Ok(None) };
    let depois = ultima_do_momento(conn, jogo_id, Momento::Depois)?.filter(|d| d.criado_em >= antes.criado_em);
    Ok(Some(AntesDepois { antes, depois }))
}

/// O que o "Vai rodar?" mostra de quem já mediu o jogo: a última medição "antes" e o erro da faixa
pub fn medicao_propria(conn: &Connection, jogo_id: &str) -> Result<Option<MedicaoPropria>> {
    Ok(ultima_do_momento(conn, jogo_id, Momento::Antes)?.map(|m| MedicaoPropria {
        media_fps: m.media_fps,
        erro_pct: m.faixa_min.zip(m.faixa_max).and_then(|(min, max)| erro_da_estimativa(m.media_fps, min, max)).map(|e| e.erro_pct),
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    Dentro,
    Acima,
    Abaixo,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ErroEstimativa {
    pub situacao: Situacao,
    /// Distância até a borda mais próxima da faixa, em % do FPS medido (como no quadro aprovado)
    pub erro_pct: f64,
}

/// Erro da estimativa: distância entre o FPS medido e a borda mais próxima da faixa, em % do medido.
/// Faixa invertida (`min > max`) ou medição não positiva não tem erro calculável
pub fn erro_da_estimativa(medido: f64, min: u32, max: u32) -> Option<ErroEstimativa> {
    if !medido.is_finite() || medido <= 0.0 || min > max {
        return None;
    }
    let (min, max) = (f64::from(min), f64::from(max));
    let situacao = if medido < min {
        Situacao::Abaixo
    } else if medido > max {
        Situacao::Acima
    } else {
        Situacao::Dentro
    };
    let distancia = (medido - min).abs().min((medido - max).abs());
    Some(ErroEstimativa { situacao, erro_pct: distancia / medido * 100.0 })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LinhaPrecisao {
    pub jogo_id: String,
    pub jogo_nome: String,
    pub faixa_min: u32,
    pub faixa_max: u32,
    pub medido_fps: f64,
    pub situacao: Situacao,
    pub erro_pct: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Precisao {
    pub jogos_medidos: u32,
    pub dentro_da_faixa: u32,
    pub erro_medio_pct: Option<f64>,
    pub linhas: Vec<LinhaPrecisao>,
}

/// Precisão real da estimativa: a última medição "antes" de cada jogo que tinha faixa estimada
/// (a faixa descreve o PC como ele estava, sem as otimizações)
pub fn precisao(conn: &Connection) -> Result<Precisao> {
    let mut consulta = conn.prepare(
        "SELECT jogo_id, media_fps, faixa_min, faixa_max FROM medicoes_fps m
         WHERE momento = 'antes' AND faixa_min IS NOT NULL AND faixa_max IS NOT NULL
           AND id = (SELECT id FROM medicoes_fps WHERE jogo_id = m.jogo_id AND momento = 'antes'
                     AND faixa_min IS NOT NULL ORDER BY criado_em DESC, id DESC LIMIT 1)
         ORDER BY jogo_id",
    )?;
    let linhas: Vec<LinhaPrecisao> = consulta
        .query_map([], |l| Ok((l.get::<_, String>(0)?, l.get::<_, f64>(1)?, l.get::<_, u32>(2)?, l.get::<_, u32>(3)?)))?
        .filter_map(|r| r.ok())
        .filter_map(|(jogo_id, medido, min, max)| {
            let e = erro_da_estimativa(medido, min, max)?;
            let jogo_nome = super::catalogo::jogo_por_id(&jogo_id).map_or_else(|| jogo_id.clone(), |j| j.nome.to_string());
            Some(LinhaPrecisao { jogo_id, jogo_nome, faixa_min: min, faixa_max: max, medido_fps: medido, situacao: e.situacao, erro_pct: e.erro_pct })
        })
        .collect();
    let n = linhas.len() as u32;
    Ok(Precisao {
        jogos_medidos: n,
        dentro_da_faixa: linhas.iter().filter(|l| l.situacao == Situacao::Dentro).count() as u32,
        erro_medio_pct: (n > 0).then(|| linhas.iter().map(|l| l.erro_pct).sum::<f64>() / f64::from(n)),
        linhas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conexao() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(TABELAS).unwrap();
        c
    }

    fn stats(media: f64) -> Estatisticas {
        Estatisticas { quadros: 3600, media_fps: media, low1_fps: media * 0.7, frame_time_ms: 1000.0 / media, p95_ms: 20.0, p99_ms: 30.0, serie_ms: vec![10.0, 12.5] }
    }

    fn medicao(jogo: &str, m: Momento, quando: i64, media: f64, faixa: Option<(u32, u32)>) -> Medicao {
        Medicao::nova(jogo, m, quando, 60, &stats(media), faixa)
    }

    #[test]
    fn grava_e_le_de_volta() {
        let c = conexao();
        let m = medicao("jogo-a", Momento::Antes, 100, 47.0, Some((40, 55)));
        gravar(&c, &m).unwrap();
        assert_eq!(ultima_do_jogo(&c, "jogo-a").unwrap(), Some(m));
        assert_eq!(ultima_do_jogo(&c, "outro").unwrap(), None);
        assert_eq!(ultima_do_jogo(&c, "").unwrap(), None);
    }

    #[test]
    fn antes_depois_pega_os_mais_recentes_e_ignora_depois_velho() {
        let c = conexao();
        assert_eq!(antes_depois(&c, "jogo-a").unwrap(), None);
        gravar(&c, &medicao("jogo-a", Momento::Antes, 100, 40.0, None)).unwrap();
        let so_antes = antes_depois(&c, "jogo-a").unwrap().unwrap();
        assert!(so_antes.depois.is_none());
        gravar(&c, &medicao("jogo-a", Momento::Depois, 200, 50.0, None)).unwrap();
        assert_eq!(antes_depois(&c, "jogo-a").unwrap().unwrap().depois.unwrap().media_fps, 50.0);
        // Novo "antes" depois do "depois": o par antigo deixa de valer
        gravar(&c, &medicao("jogo-a", Momento::Antes, 300, 41.0, None)).unwrap();
        let par = antes_depois(&c, "jogo-a").unwrap().unwrap();
        assert_eq!(par.antes.media_fps, 41.0);
        assert!(par.depois.is_none());
        // Outro jogo não se mistura
        assert!(antes_depois(&c, "jogo-b").unwrap().is_none());
    }

    #[test]
    fn erro_da_estimativa_segue_o_quadro_aprovado() {
        let dentro = erro_da_estimativa(52.0, 40, 55).unwrap();
        assert_eq!(dentro.situacao, Situacao::Dentro);
        assert!((dentro.erro_pct - 5.77).abs() < 0.01);
        let acima = erro_da_estimativa(94.0, 70, 90).unwrap();
        assert_eq!((acima.situacao, acima.erro_pct.round()), (Situacao::Acima, 4.0));
        let abaixo = erro_da_estimativa(30.0, 40, 55).unwrap();
        assert_eq!((abaixo.situacao, abaixo.erro_pct.round()), (Situacao::Abaixo, 33.0));
        // Limites da faixa contam como dentro
        assert_eq!(erro_da_estimativa(55.0, 40, 55).unwrap().situacao, Situacao::Dentro);
    }

    #[test]
    fn erro_da_estimativa_recusa_entrada_invalida() {
        assert!(erro_da_estimativa(0.0, 40, 55).is_none());
        assert!(erro_da_estimativa(-5.0, 40, 55).is_none());
        assert!(erro_da_estimativa(f64::NAN, 40, 55).is_none());
        assert!(erro_da_estimativa(f64::INFINITY, 40, 55).is_none());
        assert!(erro_da_estimativa(50.0, 60, 40).is_none());
    }

    #[test]
    fn precisao_usa_so_o_ultimo_antes_com_faixa() {
        let c = conexao();
        let vazia = precisao(&c).unwrap();
        assert_eq!((vazia.jogos_medidos, vazia.dentro_da_faixa, vazia.erro_medio_pct), (0, 0, None));
        gravar(&c, &medicao("jogo-a", Momento::Antes, 100, 20.0, Some((40, 55)))).unwrap();
        gravar(&c, &medicao("jogo-a", Momento::Antes, 200, 52.0, Some((40, 55)))).unwrap();
        gravar(&c, &medicao("jogo-a", Momento::Depois, 300, 70.0, Some((40, 55)))).unwrap();
        gravar(&c, &medicao("jogo-b", Momento::Antes, 150, 94.0, Some((70, 90)))).unwrap();
        // Jogo sem faixa (fora da lista curada) não entra na precisão
        gravar(&c, &medicao("jogo-c", Momento::Antes, 160, 60.0, None)).unwrap();
        let p = precisao(&c).unwrap();
        assert_eq!((p.jogos_medidos, p.dentro_da_faixa), (2, 1));
        assert_eq!(p.linhas.iter().map(|l| l.jogo_id.as_str()).collect::<Vec<_>>(), ["jogo-a", "jogo-b"]);
        assert_eq!(p.linhas[0].medido_fps, 52.0);
        let esperado = (3.0 / 52.0 * 100.0 + 4.0 / 94.0 * 100.0) / 2.0;
        assert!((p.erro_medio_pct.unwrap() - esperado).abs() < 1e-9);
    }

    #[test]
    fn medicao_propria_traz_o_erro_so_com_faixa() {
        let c = conexao();
        assert_eq!(medicao_propria(&c, "jogo-a").unwrap(), None);
        gravar(&c, &medicao("jogo-a", Momento::Antes, 100, 94.0, Some((70, 90)))).unwrap();
        gravar(&c, &medicao("jogo-b", Momento::Antes, 100, 60.0, None)).unwrap();
        gravar(&c, &medicao("jogo-c", Momento::Depois, 100, 60.0, None)).unwrap();
        let a = medicao_propria(&c, "jogo-a").unwrap().unwrap();
        assert_eq!(a.media_fps, 94.0);
        assert!((a.erro_pct.unwrap() - 4.255).abs() < 0.01);
        assert_eq!(medicao_propria(&c, "jogo-b").unwrap().unwrap().erro_pct, None);
        // Só um "depois" não é medição de referência da estimativa
        assert_eq!(medicao_propria(&c, "jogo-c").unwrap(), None);
    }

    #[test]
    fn momento_so_aceita_antes_e_depois() {
        assert_eq!(Momento::de_texto("antes"), Some(Momento::Antes));
        assert_eq!(Momento::de_texto("depois"), Some(Momento::Depois));
        for ruim in ["", "Antes", "agora", "antes ", "1; DROP TABLE medicoes_fps"] {
            assert_eq!(Momento::de_texto(ruim), None, "{ruim:?}");
        }
    }
}
