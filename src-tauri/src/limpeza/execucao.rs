//! Executa a limpeza (RN23b.3 a RN23b.8). Recebe só ids do plano gerado aqui (D-035): o caminho
//! que vai para a lixeira é o que o backend listou, nunca um texto da tela. Nada pede administrador.

use super::lixeira::{ErroRestaurar, Lixeira};
use super::regras::{eh_link, medir, nunca_entra};
use super::registro::{self, EstadoLimpeza, NovoItem, TipoLimpeza};
use super::tipos::{Categoria, Confianca, EstadoItem, ItemPlano, ItemPulado, Plano, formatar_mb};
use crate::historico::db::Db;
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Andamento da limpeza para a tela: itens já tratados (movidos ou pulados), total e bytes liberados até agora
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProgressoLimpeza {
    pub feitos: u32,
    pub total: u32,
    pub bytes: u64,
}

/// Evento Tauri com o andamento (ver `comandos.rs`)
pub const EVENTO_PROGRESSO: &str = "limpeza-progresso";

/// No máximo ~4 avisos por segundo: a tela não precisa de mais e o canal não enche
const INTERVALO_PROGRESSO: Duration = Duration::from_millis(250);

/// Decide quais avisos de progresso saem: o primeiro e o último sempre, os do meio só a cada intervalo
struct Limitador {
    intervalo: Duration,
    ultimo: Option<Instant>,
}

impl Limitador {
    fn liberar(&mut self, agora: Instant, ultimo_aviso: bool) -> bool {
        let passou = self.ultimo.is_none_or(|u| agora.duration_since(u) >= self.intervalo);
        if passou || ultimo_aviso {
            self.ultimo = Some(agora);
            return true;
        }
        false
    }
}

/// Sem ouvinte (testes, Desfazer)
pub fn sem_progresso(_: ProgressoLimpeza) {}

pub struct Contexto<'a> {
    pub db: &'a Mutex<Db>,
    pub lixeira: &'a dyn Lixeira,
    pub raizes_sistema: &'a [&'a str],
    pub agora: i64,
    pub ao_progredir: &'a (dyn Fn(ProgressoLimpeza) + Send + Sync),
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoLimpeza {
    pub limpeza_id: i64,
    /// Itens movidos para a lixeira (ou apagados de vez)
    pub quantidade: u32,
    pub bytes: u64,
    pub pulados: Vec<ItemPulado>,
    pub resumo: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AvisoDesfazer {
    pub caminho: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoDesfazer {
    pub limpeza_id: i64,
    pub restaurados: u32,
    pub bytes: u64,
    /// Itens que continuam na lixeira (colisão com algo no caminho original)
    pub avisos: Vec<AvisoDesfazer>,
    /// Itens que já não estão na lixeira
    pub indisponiveis: u32,
    pub resumo: String,
}

fn com_db<T>(db: &Mutex<Db>, f: impl FnOnce(&Db) -> rusqlite::Result<T>) -> Result<T, String> {
    let guarda = db.lock().unwrap_or_else(|e| e.into_inner());
    f(&guarda).map_err(|e| format!("Não foi possível gravar o registro da limpeza: {e}"))
}

/// Itens do plano pelos ids, sem repetir. Id que não é do plano recusa tudo.
fn escolher<'p>(plano: &'p Plano, ids: &[u32]) -> Result<Vec<&'p ItemPlano>, String> {
    if ids.is_empty() {
        return Err("Nenhum item selecionado.".into());
    }
    let mut escolhidos: Vec<&ItemPlano> = vec![];
    for id in ids {
        let item = plano
            .itens
            .iter()
            .find(|i| i.id == *id)
            .ok_or("Há item que não está no plano. Analise o disco de novo.")?;
        if !escolhidos.iter().any(|e| e.id == item.id) {
            escolhidos.push(item);
        }
    }
    Ok(escolhidos)
}

/// RN23b.3: refaz a checagem logo antes de agir; qualquer dúvida pula o item
fn conferir(ctx: &Contexto, item: &ItemPlano) -> Result<(), String> {
    if let Some(referencia) = &item.origem.referencia_lixeira {
        return if ctx.lixeira.existe(referencia) { Ok(()) } else { Err("O item já não está na lixeira.".into()) };
    }
    let caminho = Path::new(&item.caminho);
    let metadados = std::fs::symlink_metadata(caminho).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "O item já não existe.".to_string(),
        std::io::ErrorKind::PermissionDenied => "Sem permissão para ler o item.".to_string(),
        _ => format!("Não foi possível ler o item: {e}"),
    })?;
    if eh_link(&metadados) {
        return Err("O item virou um link; a limpeza não segue links.".into());
    }
    let raiz_metadados = std::fs::symlink_metadata(&item.origem.raiz).map_err(|_| "A pasta de origem sumiu.".to_string())?;
    if eh_link(&raiz_metadados) {
        return Err("A pasta de origem virou um link.".into());
    }
    let canonico = std::fs::canonicalize(caminho).map_err(|_| "O caminho não pôde ser confirmado.".to_string())?;
    let raiz = std::fs::canonicalize(&item.origem.raiz).map_err(|_| "A pasta de origem sumiu.".to_string())?;
    let relativo = caminho.strip_prefix(&item.origem.raiz).map_err(|_| "O item está fora da pasta permitida.".to_string())?;
    // Dentro da raiz E sem nenhum link no meio do caminho: o canônico é a raiz canônica mais o relativo
    if !canonico.starts_with(&raiz) || canonico != raiz.join(relativo) {
        return Err("O item está fora da pasta permitida.".into());
    }
    if let Some(motivo) = nunca_entra(&canonico, ctx.raizes_sistema) {
        return Err(format!("{motivo}: não entra na limpeza."));
    }
    let medida = medir(caminho).map_err(|r| r.texto())?;
    if medida.bytes != item.bytes || medida.modificado_em != item.origem.modificado_em {
        return Err("O item mudou desde a análise.".into());
    }
    Ok(())
}

fn pluralizar(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

/// Grava tudo como pendente, age item a item e atualiza o estado de cada um (RN23b.4).
/// `acao` devolve a referência da lixeira (vazia se não houver) ou o motivo de não ter agido.
fn processar(
    ctx: &Contexto,
    tipo: TipoLimpeza,
    itens: &[&ItemPlano],
    estado_final: EstadoItem,
    acao: &dyn Fn(&ItemPlano) -> Result<String, String>,
) -> Result<ResultadoLimpeza, String> {
    let novos: Vec<NovoItem> = itens
        .iter()
        .map(|i| NovoItem {
            caminho: &i.caminho,
            tipo: i.tipo,
            bytes: i.bytes,
            modificado_em: i.origem.modificado_em,
            categoria: i.categoria,
        })
        .collect();
    // Se não der para gravar o registro, nada é apagado
    let (limpeza_id, registros) = com_db(ctx.db, |db| registro::iniciar(db, ctx.agora, tipo, &novos))?;

    let total = itens.len() as u32;
    let mut limitador = Limitador { intervalo: INTERVALO_PROGRESSO, ultimo: None };
    let mut avisar = |feitos: u32, bytes: u64| {
        if limitador.liberar(Instant::now(), feitos == total) {
            (ctx.ao_progredir)(ProgressoLimpeza { feitos, total, bytes });
        }
    };
    avisar(0, 0);
    let (mut quantidade, mut bytes, mut pulados) = (0u32, 0u64, vec![]);
    // Itens movidos cuja lixeira não devolveu referência: resolvidos todos de uma vez no fim
    let mut sem_referencia: Vec<(i64, &str)> = vec![];
    for (feitos, (item, registro_id)) in itens.iter().zip(registros).enumerate() {
        match conferir(ctx, item).and_then(|_| acao(item)) {
            Ok(referencia) => {
                let ref_opcional = (!referencia.is_empty()).then_some(referencia.as_str());
                com_db(ctx.db, |db| registro::marcar_item(db, registro_id, estado_final, ref_opcional, None))?;
                if referencia.is_empty() && estado_final == EstadoItem::NaLixeira {
                    sem_referencia.push((registro_id, item.caminho.as_str()));
                }
                quantidade += 1;
                bytes += item.bytes;
            }
            Err(motivo) => {
                com_db(ctx.db, |db| registro::marcar_item(db, registro_id, EstadoItem::Pulado, None, Some(&motivo)))?;
                pulados.push(ItemPulado { id: item.id, caminho: item.caminho.clone(), motivo });
            }
        }
        avisar(feitos as u32 + 1, bytes);
    }
    // Uma consulta à lixeira para todos (consultar item a item custava O(n) cada: O(n²) no total)
    if !sem_referencia.is_empty() {
        let caminhos: Vec<&Path> = sem_referencia.iter().map(|(_, c)| Path::new(*c)).collect();
        let referencias = ctx.lixeira.referencias(&caminhos);
        for ((registro_id, _), referencia) in sem_referencia.iter().zip(referencias) {
            if !referencia.is_empty() {
                com_db(ctx.db, |db| registro::marcar_item(db, *registro_id, estado_final, Some(&referencia), None))?;
            }
        }
    }
    com_db(ctx.db, |db| registro::marcar_limpeza(db, limpeza_id, EstadoLimpeza::Concluida))?;

    let verbo = if tipo == TipoLimpeza::Limpeza { "movidos para a lixeira" } else { "apagados de vez" };
    let mut resumo = format!("{} {verbo}", formatar_mb(bytes));
    if !pulados.is_empty() {
        resumo += &format!(" · {}", pluralizar(pulados.len(), "item pulado", "itens pulados"));
    }
    Ok(ResultadoLimpeza { limpeza_id, quantidade, bytes, pulados, resumo })
}

/// Move os itens escolhidos para a lixeira. A lixeira do sistema só se apaga de vez.
pub fn executar(ctx: &Contexto, plano: &Plano, ids: &[u32]) -> Result<ResultadoLimpeza, String> {
    let itens = escolher(plano, ids)?;
    if itens.iter().any(|i| i.categoria == Categoria::LixeiraSistema) {
        return Err("O conteúdo da lixeira do sistema só pode ser apagado de vez.".into());
    }
    processar(ctx, TipoLimpeza::Limpeza, &itens, EstadoItem::NaLixeira, &|item| {
        let referencia = ctx.lixeira.mover(Path::new(&item.caminho))?;
        // Só vale como movido se o original saiu do lugar
        if std::fs::symlink_metadata(&item.caminho).is_ok() {
            return Err("O item continua no lugar depois de movido.".into());
        }
        Ok(referencia)
    })
}

/// RN23b.8: só itens de "revisar", só com a confirmação extra, sem Desfazer
pub fn apagar_de_vez(ctx: &Contexto, plano: &Plano, ids: &[u32], confirmado: bool) -> Result<ResultadoLimpeza, String> {
    if !confirmado {
        return Err("Apagar de vez precisa da confirmação extra.".into());
    }
    let itens = escolher(plano, ids)?;
    if itens.iter().any(|i| i.confianca != Confianca::Media) {
        return Err("Só itens de \"revisar\" podem ser apagados de vez.".into());
    }
    processar(ctx, TipoLimpeza::ApagarDeVez, &itens, EstadoItem::ApagadoDeVez, &|item| {
        if let Some(referencia) = &item.origem.referencia_lixeira {
            ctx.lixeira.apagar_de_vez(referencia)?;
        } else {
            let caminho = Path::new(&item.caminho);
            let r = if item.tipo == super::tipos::TipoItem::Pasta {
                std::fs::remove_dir_all(caminho)
            } else {
                std::fs::remove_file(caminho)
            };
            r.map_err(|e| match e.kind() {
                std::io::ErrorKind::PermissionDenied => "Sem permissão para apagar (ou o item está em uso).".to_string(),
                _ => format!("Não foi possível apagar: {e}"),
            })?;
        }
        Ok(String::new())
    })
}

/// RN23b.7: restaura os itens `na_lixeira` da limpeza, sem sobrescrever nada
pub fn desfazer(ctx: &Contexto, limpeza_id: i64) -> Result<ResultadoDesfazer, String> {
    let registro = com_db(ctx.db, |db| registro::limpeza(db, limpeza_id))?
        .ok_or("Essa limpeza não está mais no registro (ele vale por 30 dias).")?;
    if registro.tipo == TipoLimpeza::ApagarDeVez {
        return Err("Itens apagados de vez não podem ser desfeitos.".into());
    }
    let (mut restaurados, mut bytes, mut avisos, mut indisponiveis) = (0u32, 0u64, vec![], 0u32);
    for item in registro.itens.iter().filter(|i| i.estado == EstadoItem::NaLixeira) {
        let referencia = item.referencia_lixeira.clone().unwrap_or_default();
        let (estado, motivo) = if !referencia.is_empty() && !ctx.lixeira.existe(&referencia) {
            (EstadoItem::Indisponivel, Some("Você já tirou este item da lixeira.".to_string()))
        } else {
            match ctx.lixeira.restaurar(&referencia, Path::new(&item.caminho)) {
                Ok(()) => (EstadoItem::Restaurado, None),
                Err(ErroRestaurar::Colisao) => {
                    (EstadoItem::NaLixeira, Some("Já existe algo neste lugar; o item não foi sobrescrito e continua na lixeira.".to_string()))
                }
                Err(ErroRestaurar::Indisponivel) => {
                    (EstadoItem::Indisponivel, Some("Este item já não está na lixeira.".to_string()))
                }
                Err(ErroRestaurar::Outro(e)) => (EstadoItem::NaLixeira, Some(format!("Não foi possível restaurar: {e}"))),
            }
        };
        com_db(ctx.db, |db| registro::marcar_item(db, item.id, estado, None, motivo.as_deref()))?;
        match estado {
            EstadoItem::Restaurado => {
                restaurados += 1;
                bytes += item.bytes;
            }
            EstadoItem::Indisponivel => indisponiveis += 1,
            _ => avisos.push(AvisoDesfazer { caminho: item.caminho.clone(), motivo: motivo.unwrap_or_default() }),
        }
    }
    if avisos.is_empty() {
        com_db(ctx.db, |db| registro::marcar_limpeza(db, limpeza_id, EstadoLimpeza::Desfeita))?;
    }
    let mut resumo = format!("{} restaurados ({})", pluralizar(restaurados as usize, "item", "itens"), formatar_mb(bytes));
    if !avisos.is_empty() {
        resumo += &format!(" · {} no lugar original, sem sobrescrever", pluralizar(avisos.len(), "item já existe", "itens já existem"));
    }
    if indisponiveis > 0 {
        resumo += &format!(" · {} da lixeira", pluralizar(indisponiveis as usize, "item já saiu", "itens já saíram"));
    }
    Ok(ResultadoDesfazer { limpeza_id, restaurados, bytes, avisos, indisponiveis, resumo })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpeza::alvos::{Alvo, Modo};
    use crate::limpeza::lixeira::LixeiraFalsa;
    use crate::limpeza::plano::gerar;
    use crate::limpeza::regras::teste::{Pasta, envelhecer};
    use crate::limpeza::tipos::TipoItem;
    use std::path::{Path, PathBuf};

    const AGORA: i64 = 2_000_000_000;

    struct Cenario {
        p: Pasta,
        db: Mutex<Db>,
        lixeira: LixeiraFalsa,
    }

    impl Cenario {
        fn novo(rotulo: &str) -> Self {
            let p = Pasta::nova(rotulo);
            let lixeira = LixeiraFalsa::nova(p.0.join("lixeira"));
            Cenario { p, db: Mutex::new(Db::abrir(Path::new(":memory:")).unwrap()), lixeira }
        }

        fn ctx(&self) -> Contexto<'_> {
            Contexto { db: &self.db, lixeira: &self.lixeira, raizes_sistema: &[], agora: AGORA, ao_progredir: &sem_progresso }
        }

        /// Arquivo velho em `<pasta>/<nome>` (temp = Alta, logs = Média)
        fn velho(&self, pasta: &str, nome: &str, bytes: usize) -> PathBuf {
            let f = self.p.arquivo(&format!("{pasta}/{nome}"), bytes);
            envelhecer(&f, AGORA, 40, 0);
            f
        }

        fn plano(&self) -> Plano {
            let alvo = |c, pasta: &str, dias| Alvo { categoria: c, raiz: self.p.0.join(pasta), modo: Modo::Entradas, dias, filtro: |_| true };
            gerar(
                &[alvo(Categoria::TemporariosUsuario, "temp", Some(7)), alvo(Categoria::Logs, "logs", Some(30))],
                &[],
                AGORA,
                Some(&self.lixeira),
            )
        }

        fn id(plano: &Plano, nome: &str) -> u32 {
            plano.itens.iter().find(|i| i.nome == nome).unwrap().id
        }

        fn registro(&self, id: i64) -> registro::RegistroLimpeza {
            registro::limpeza(&self.db.lock().unwrap(), id).unwrap().unwrap()
        }
    }

    #[test]
    fn executar_move_para_a_lixeira_registra_e_resume() {
        let c = Cenario::novo("exec-ok");
        let a = c.velho("temp", "a.tmp", 1_500_000);
        c.velho("temp", "b.tmp", 500_000);
        let plano = c.plano();
        let r = executar(&c.ctx(), &plano, &[Cenario::id(&plano, "a.tmp")]).unwrap();

        assert!(!a.exists());
        assert!(c.p.0.join("temp/b.tmp").exists(), "o que não foi escolhido fica");
        assert_eq!((r.quantidade, r.bytes), (1, 1_500_000));
        assert_eq!(r.resumo, "1,5 MB movidos para a lixeira");
        let reg = c.registro(r.limpeza_id);
        assert_eq!(reg.estado, EstadoLimpeza::Concluida);
        assert_eq!(reg.itens[0].estado, EstadoItem::NaLixeira);
        assert!(reg.itens[0].referencia_lixeira.is_some());
        assert!(reg.pode_desfazer);
    }

    /// Lixeira que, ao mover, confere no banco que o item já está gravado como pendente
    struct Espia<'a> {
        interna: &'a LixeiraFalsa,
        db: &'a Mutex<Db>,
        estados_vistos: Mutex<Vec<EstadoItem>>,
    }

    impl Lixeira for Espia<'_> {
        fn mover(&self, caminho: &Path) -> Result<String, String> {
            let guarda = self.db.lock().unwrap();
            let itens = registro::itens_da_limpeza(&guarda, 1).unwrap();
            let visto = itens.iter().find(|i| Path::new(&i.caminho) == caminho).map(|i| i.estado);
            self.estados_vistos.lock().unwrap().push(visto.unwrap_or(EstadoItem::Indisponivel));
            drop(guarda);
            self.interna.mover(caminho)
        }
        fn restaurar(&self, r: &str, o: &Path) -> Result<(), ErroRestaurar> {
            self.interna.restaurar(r, o)
        }
        fn existe(&self, r: &str) -> bool {
            self.interna.existe(r)
        }
        fn listar(&self) -> Result<Vec<crate::limpeza::lixeira::EntradaLixeira>, String> {
            self.interna.listar()
        }
        fn apagar_de_vez(&self, r: &str) -> Result<(), String> {
            self.interna.apagar_de_vez(r)
        }
    }

    #[test]
    fn o_registro_e_gravado_antes_de_mover() {
        let c = Cenario::novo("exec-antes");
        c.velho("temp", "a.tmp", 10);
        c.velho("temp", "b.tmp", 10);
        let plano = c.plano();
        let espia = Espia { interna: &c.lixeira, db: &c.db, estados_vistos: Mutex::new(vec![]) };
        let ctx = Contexto { db: &c.db, lixeira: &espia, raizes_sistema: &[], agora: AGORA, ao_progredir: &sem_progresso };
        executar(&ctx, &plano, &[0, 1]).unwrap();
        // Ao mover o primeiro, o segundo (e ele mesmo) já estavam gravados como pendentes
        assert_eq!(*espia.estados_vistos.lock().unwrap(), [EstadoItem::Pendente, EstadoItem::Pendente]);
    }

    #[test]
    fn sem_conseguir_gravar_o_registro_nada_e_movido() {
        let c = Cenario::novo("exec-sem-registro");
        let a = c.velho("temp", "a.tmp", 10);
        let plano = c.plano();
        c.db.lock().unwrap().conexao().execute_batch("DROP TABLE limpeza_itens").unwrap();
        assert!(executar(&c.ctx(), &plano, &[0]).is_err());
        assert!(a.exists());
    }

    #[test]
    fn id_fora_do_plano_vazio_ou_da_lixeira_do_sistema_e_recusado() {
        let c = Cenario::novo("exec-ids");
        let lixo = c.p.arquivo("fora/x.txt", 5);
        c.lixeira.mover(&lixo).unwrap();
        let a = c.velho("temp", "a.tmp", 10);
        let plano = c.plano();
        assert!(executar(&c.ctx(), &plano, &[]).is_err());
        assert!(executar(&c.ctx(), &plano, &[0, 99]).is_err());
        let id_lixeira = plano.itens.iter().find(|i| i.categoria == Categoria::LixeiraSistema).unwrap().id;
        assert!(executar(&c.ctx(), &plano, &[id_lixeira]).unwrap_err().contains("apagado de vez"));
        assert!(a.exists(), "recusa total: nada foi movido");
        // Nenhuma limpeza gravada por pedidos recusados
        assert!(registro::historico(&c.db.lock().unwrap(), AGORA).unwrap().is_empty());
    }

    #[test]
    fn item_alterado_depois_do_plano_e_pulado() {
        let c = Cenario::novo("exec-alterado");
        let maior = c.velho("temp", "cresceu.tmp", 10);
        let data = c.velho("temp", "mudou-data.tmp", 10);
        let igual = c.velho("temp", "igual.tmp", 10);
        let plano = c.plano();
        std::fs::write(&maior, vec![b'y'; 11]).unwrap(); // tamanho e data novos
        envelhecer(&data, AGORA, 41, 0); // mesmo tamanho, outra data
        let r = executar(&c.ctx(), &plano, &[0, 1, 2]).unwrap();

        assert!(maior.exists() && data.exists(), "alterados ficam onde estavam");
        assert!(!igual.exists());
        assert_eq!((r.quantidade, r.pulados.len()), (1, 2));
        assert!(r.pulados.iter().all(|p| p.motivo.contains("mudou")));
        assert_eq!(r.resumo, "0,0 MB movidos para a lixeira · 2 itens pulados");
        let estados: Vec<_> = c.registro(r.limpeza_id).itens.iter().map(|i| i.estado).collect();
        assert_eq!(estados.iter().filter(|e| **e == EstadoItem::Pulado).count(), 2);
    }

    #[test]
    fn item_que_sumiu_e_pulado() {
        let c = Cenario::novo("exec-sumiu");
        let a = c.velho("temp", "a.tmp", 10);
        let plano = c.plano();
        std::fs::remove_file(a).unwrap();
        let r = executar(&c.ctx(), &plano, &[0]).unwrap();
        assert_eq!((r.quantidade, r.pulados[0].motivo.as_str()), (0, "O item já não existe."));
    }

    #[cfg(unix)]
    #[test]
    fn item_trocado_por_link_e_pulado_e_o_alvo_do_link_fica_intacto() {
        let c = Cenario::novo("exec-link");
        let a = c.velho("temp", "a.tmp", 10);
        let alvo_do_link = c.p.arquivo("fora/importante.txt", 10);
        let plano = c.plano();
        std::fs::remove_file(&a).unwrap();
        std::os::unix::fs::symlink(&alvo_do_link, &a).unwrap();
        let r = executar(&c.ctx(), &plano, &[0]).unwrap();
        assert!(r.pulados[0].motivo.contains("link"));
        assert!(alvo_do_link.exists() && std::fs::symlink_metadata(&a).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn pasta_de_origem_trocada_por_link_pula_o_item() {
        let c = Cenario::novo("exec-raiz-link");
        c.velho("temp", "a.tmp", 10);
        let plano = c.plano();
        std::fs::rename(c.p.0.join("temp"), c.p.0.join("temp-real")).unwrap();
        std::os::unix::fs::symlink(c.p.0.join("temp-real"), c.p.0.join("temp")).unwrap();
        let r = executar(&c.ctx(), &plano, &[0]).unwrap();
        assert_eq!(r.quantidade, 0);
        assert!(c.p.0.join("temp-real/a.tmp").exists());
    }

    #[test]
    fn item_fora_da_raiz_permitida_e_pulado() {
        let c = Cenario::novo("exec-raiz");
        let a = c.velho("temp", "a.tmp", 10);
        let mut plano = c.plano();
        plano.itens[0].origem.raiz = c.p.0.join("logs"); // o item não está nessa raiz
        std::fs::create_dir_all(c.p.0.join("logs")).unwrap();
        let r = executar(&c.ctx(), &plano, &[0]).unwrap();
        assert!(r.pulados[0].motivo.contains("fora da pasta permitida"));
        assert!(a.exists());
    }

    #[test]
    fn nunca_entra_vale_de_novo_na_hora_de_apagar() {
        let c = Cenario::novo("exec-nunca");
        let a = c.velho("temp", "a.tmp", 10);
        let plano = c.plano();
        // Hoje o primeiro componente do caminho virou "sistema": a checagem final recusa
        let primeiro = c.p.0.components().nth(1).unwrap().as_os_str().to_string_lossy().to_lowercase();
        let ctx = Contexto { raizes_sistema: &[primeiro.as_str()], ..c.ctx() };
        let r = executar(&ctx, &plano, &[0]).unwrap();
        assert!(r.pulados[0].motivo.contains("Pasta do sistema"));
        assert!(a.exists());
    }

    #[test]
    fn em_uso_ou_sem_permissao_pula_com_motivo_e_continua() {
        let c = Cenario::novo("exec-uso");
        let travado = c.velho("temp", "travado.tmp", 10);
        let livre = c.velho("temp", "livre.tmp", 20);
        let plano = c.plano();
        c.lixeira.recusa.lock().unwrap().push((travado.clone(), "Sem permissão para mover (ou o item está em uso)".into()));
        let r = executar(&c.ctx(), &plano, &[0, 1]).unwrap();
        assert!(travado.exists() && !livre.exists());
        assert_eq!((r.quantidade, r.pulados.len()), (1, 1));
        assert!(r.pulados[0].motivo.contains("em uso"));
        assert!(r.resumo.contains("1 item pulado"));
        let reg = c.registro(r.limpeza_id);
        assert_eq!(reg.estado, EstadoLimpeza::Concluida);
        assert!(reg.itens.iter().any(|i| i.estado == EstadoItem::Pulado && i.motivo.is_some()));
    }

    // ---- Desfazer ----

    fn limpar(c: &Cenario, nomes: &[&str]) -> (Vec<PathBuf>, i64) {
        let caminhos: Vec<PathBuf> = nomes.iter().map(|n| c.velho("temp", n, 100)).collect();
        let plano = c.plano();
        let ids: Vec<u32> = nomes.iter().map(|n| Cenario::id(&plano, n)).collect();
        let r = executar(&c.ctx(), &plano, &ids).unwrap();
        (caminhos, r.limpeza_id)
    }

    #[test]
    fn desfazer_restaura_e_marca_restaurado() {
        let c = Cenario::novo("desf-ok");
        let (caminhos, id) = limpar(&c, &["a.tmp", "b.tmp"]);
        let r = desfazer(&c.ctx(), id).unwrap();
        assert!(caminhos.iter().all(|p| p.exists()));
        assert_eq!((r.restaurados, r.bytes, r.avisos.len(), r.indisponiveis), (2, 200, 0, 0));
        let reg = c.registro(id);
        assert!(reg.itens.iter().all(|i| i.estado == EstadoItem::Restaurado));
        assert_eq!(reg.estado, EstadoLimpeza::Desfeita);
        assert!(!reg.pode_desfazer);
        // Segunda vez: nada a restaurar
        assert_eq!(desfazer(&c.ctx(), id).unwrap().restaurados, 0);
    }

    #[test]
    fn desfazer_com_colisao_pula_avisa_e_nao_sobrescreve() {
        let c = Cenario::novo("desf-colisao");
        let (caminhos, id) = limpar(&c, &["a.tmp", "b.tmp"]);
        std::fs::write(&caminhos[0], b"novo conteudo").unwrap();
        let r = desfazer(&c.ctx(), id).unwrap();
        assert_eq!(std::fs::read(&caminhos[0]).unwrap(), b"novo conteudo");
        assert!(caminhos[1].exists(), "o outro item é restaurado");
        assert_eq!((r.restaurados, r.avisos.len()), (1, 1));
        assert!(r.avisos[0].motivo.contains("não foi sobrescrito"));
        let reg = c.registro(id);
        assert_eq!(reg.itens[0].estado, EstadoItem::NaLixeira, "continua na lixeira, dá para tentar de novo");
        assert!(reg.pode_desfazer);
        assert_eq!(reg.estado, EstadoLimpeza::Concluida);
        assert!(r.resumo.contains("sem sobrescrever"));
    }

    #[test]
    fn item_tirado_da_lixeira_vira_indisponivel() {
        let c = Cenario::novo("desf-indisp");
        let (caminhos, id) = limpar(&c, &["a.tmp", "b.tmp"]);
        let ref_a = c.registro(id).itens[0].referencia_lixeira.clone().unwrap();
        std::fs::remove_file(ref_a).unwrap();
        let r = desfazer(&c.ctx(), id).unwrap();
        assert_eq!((r.restaurados, r.indisponiveis), (1, 1));
        assert!(!caminhos[0].exists() && caminhos[1].exists());
        assert_eq!(c.registro(id).itens[0].estado, EstadoItem::Indisponivel);
    }

    #[test]
    fn desfazer_limpeza_que_nao_existe_ou_apagada_de_vez_e_recusado() {
        let c = Cenario::novo("desf-recusa");
        assert!(desfazer(&c.ctx(), 42).is_err());
        c.velho("logs", "l.log", 10);
        let plano = c.plano();
        let r = apagar_de_vez(&c.ctx(), &plano, &[0], true).unwrap();
        assert!(desfazer(&c.ctx(), r.limpeza_id).unwrap_err().contains("não podem ser desfeitos"));
    }

    // ---- Apagar de vez ----

    #[test]
    fn apagar_de_vez_sem_confirmacao_e_recusado_e_nada_muda() {
        let c = Cenario::novo("vez-sem-confirmar");
        let l = c.velho("logs", "l.log", 10);
        let plano = c.plano();
        assert!(apagar_de_vez(&c.ctx(), &plano, &[0], false).unwrap_err().contains("confirmação"));
        assert!(l.exists());
        assert!(registro::historico(&c.db.lock().unwrap(), AGORA).unwrap().is_empty());
    }

    #[test]
    fn apagar_de_vez_recusa_item_alta_pre_marcado() {
        let c = Cenario::novo("vez-alta");
        let t = c.velho("temp", "t.tmp", 10);
        let plano = c.plano();
        assert!(apagar_de_vez(&c.ctx(), &plano, &[0], true).unwrap_err().contains("revisar"));
        assert!(t.exists());
    }

    #[test]
    fn apagar_de_vez_apaga_item_de_revisar_e_registra() {
        let c = Cenario::novo("vez-ok");
        let l = c.velho("logs", "l.log", 2_000_000);
        let plano = c.plano();
        let r = apagar_de_vez(&c.ctx(), &plano, &[0], true).unwrap();
        assert!(!l.exists());
        assert!(std::fs::read_dir(&c.lixeira.pasta).unwrap().next().is_none(), "não passou pela lixeira");
        assert_eq!(r.resumo, "2,0 MB apagados de vez");
        let reg = c.registro(r.limpeza_id);
        assert_eq!((reg.tipo, reg.itens[0].estado), (TipoLimpeza::ApagarDeVez, EstadoItem::ApagadoDeVez));
        assert!(!reg.pode_desfazer);
    }

    #[test]
    fn apagar_de_vez_esvazia_item_da_lixeira_do_sistema() {
        let c = Cenario::novo("vez-lixeira");
        let lixo = c.p.arquivo("fora/x.txt", 7);
        let referencia = c.lixeira.mover(&lixo).unwrap();
        let plano = c.plano();
        assert_eq!(plano.itens.len(), 1);
        let r = apagar_de_vez(&c.ctx(), &plano, &[0], true).unwrap();
        assert_eq!(r.quantidade, 1);
        assert!(!c.lixeira.existe(&referencia));
    }

    #[test]
    fn apagar_de_vez_tambem_refaz_a_checagem() {
        let c = Cenario::novo("vez-recheck");
        let l = c.velho("logs", "l.log", 10);
        let plano = c.plano();
        std::fs::write(&l, b"conteudo novo maior").unwrap();
        let r = apagar_de_vez(&c.ctx(), &plano, &[0], true).unwrap();
        assert!(l.exists());
        assert_eq!(r.pulados.len(), 1);
    }

    #[test]
    fn pasta_inteira_e_movida_e_restaurada() {
        let c = Cenario::novo("exec-pasta");
        let f = c.p.arquivo("cache/Default/Cache/dados", 50);
        envelhecer(&f, AGORA, 1, 0);
        let alvo = Alvo {
            categoria: Categoria::CacheNavegador,
            raiz: c.p.0.join("cache/Default/Cache"),
            modo: Modo::PastaInteira,
            dias: None,
            filtro: |_| true,
        };
        let plano = gerar(&[alvo], &[], AGORA, None);
        assert_eq!(plano.itens[0].tipo, TipoItem::Pasta);
        let r = executar(&c.ctx(), &plano, &[0]).unwrap();
        assert!(!c.p.0.join("cache/Default/Cache").exists());
        desfazer(&c.ctx(), r.limpeza_id).unwrap();
        assert!(f.exists());
    }
    // ---- Progresso e lixeira em lote ----

    #[test]
    fn limitador_libera_o_primeiro_o_ultimo_e_um_por_intervalo() {
        let t0 = Instant::now();
        let mut l = Limitador { intervalo: Duration::from_millis(250), ultimo: None };
        assert!(l.liberar(t0, false), "o primeiro sempre sai");
        assert!(!l.liberar(t0 + Duration::from_millis(100), false));
        assert!(!l.liberar(t0 + Duration::from_millis(249), false));
        assert!(l.liberar(t0 + Duration::from_millis(250), false), "passou o intervalo");
        assert!(l.liberar(t0 + Duration::from_millis(251), true), "o último sempre sai");
    }

    #[test]
    fn executar_avisa_do_comeco_ao_fim_com_itens_e_bytes() {
        let c = Cenario::novo("exec-progresso");
        c.velho("temp", "a.tmp", 1000);
        c.velho("temp", "b.tmp", 500);
        c.velho("temp", "c.tmp", 200);
        let plano = c.plano();
        let avisos = Mutex::new(vec![]);
        let ouvir = |p: ProgressoLimpeza| avisos.lock().unwrap().push(p);
        let ctx = Contexto { ao_progredir: &ouvir, ..c.ctx() };
        executar(&ctx, &plano, &[0, 1, 2]).unwrap();
        let avisos = avisos.into_inner().unwrap();
        assert_eq!(avisos.first(), Some(&ProgressoLimpeza { feitos: 0, total: 3, bytes: 0 }));
        assert_eq!(avisos.last(), Some(&ProgressoLimpeza { feitos: 3, total: 3, bytes: 1700 }));
        assert!(avisos.windows(2).all(|w| w[0].feitos <= w[1].feitos && w[0].bytes <= w[1].bytes));
    }

    #[test]
    fn muitos_itens_nao_geram_um_aviso_por_item() {
        let c = Cenario::novo("exec-progresso-muitos");
        for i in 0..200 {
            c.velho("temp", &format!("{i}.tmp"), 10);
        }
        let plano = c.plano();
        let ids: Vec<u32> = plano.itens.iter().map(|i| i.id).collect();
        let avisos = Mutex::new(vec![]);
        let ouvir = |p: ProgressoLimpeza| avisos.lock().unwrap().push(p);
        let ctx = Contexto { ao_progredir: &ouvir, ..c.ctx() };
        let r = executar(&ctx, &plano, &ids).unwrap();
        let avisos = avisos.into_inner().unwrap();
        assert_eq!(r.quantidade, 200);
        assert!(avisos.len() < 100, "limitado no tempo: {} avisos", avisos.len());
        assert_eq!(avisos.last().map(|a| (a.feitos, a.total)), Some((200, 200)));
    }

    /// Como a lixeira do Windows: `mover` não devolve referência; `referencias` resolve em lote
    struct EmLote {
        interna: LixeiraFalsa,
        movidos: Mutex<Vec<(PathBuf, String)>>,
        consultas: std::sync::atomic::AtomicU32,
    }

    impl Lixeira for EmLote {
        fn mover(&self, caminho: &Path) -> Result<String, String> {
            let r = self.interna.mover(caminho)?;
            self.movidos.lock().unwrap().push((caminho.to_path_buf(), r));
            Ok(String::new())
        }
        fn restaurar(&self, r: &str, o: &Path) -> Result<(), ErroRestaurar> {
            self.interna.restaurar(r, o)
        }
        fn existe(&self, r: &str) -> bool {
            self.interna.existe(r)
        }
        fn listar(&self) -> Result<Vec<super::super::lixeira::EntradaLixeira>, String> {
            self.interna.listar()
        }
        fn apagar_de_vez(&self, r: &str) -> Result<(), String> {
            self.interna.apagar_de_vez(r)
        }
        fn referencias(&self, caminhos: &[&Path]) -> Vec<String> {
            self.consultas.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let movidos = self.movidos.lock().unwrap();
            caminhos.iter().map(|c| movidos.iter().find(|(m, _)| m == c).map(|(_, r)| r.clone()).unwrap_or_default()).collect()
        }
    }

    #[test]
    fn referencias_da_lixeira_sao_resolvidas_numa_consulta_so() {
        // Causa da lentidão no Windows: uma listagem da lixeira inteira por item (O(n²))
        let c = Cenario::novo("exec-lote");
        for i in 0..30 {
            c.velho("temp", &format!("{i}.tmp"), 10);
        }
        let plano = c.plano();
        let ids: Vec<u32> = plano.itens.iter().map(|i| i.id).collect();
        let em_lote = EmLote {
            interna: LixeiraFalsa::nova(c.p.0.join("lixeira2")),
            movidos: Default::default(),
            consultas: Default::default(),
        };
        let ctx = Contexto { lixeira: &em_lote, ..c.ctx() };
        let r = executar(&ctx, &plano, &ids).unwrap();
        assert_eq!(r.quantidade, 30);
        assert_eq!(em_lote.consultas.load(std::sync::atomic::Ordering::SeqCst), 1);
        let reg = c.registro(r.limpeza_id);
        assert!(reg.itens.iter().all(|i| i.estado == EstadoItem::NaLixeira && i.referencia_lixeira.is_some()));
        // O Desfazer usa a referência gravada em lote
        let d = desfazer(&ctx, r.limpeza_id).unwrap();
        assert_eq!(d.restaurados, 30);
    }
}
