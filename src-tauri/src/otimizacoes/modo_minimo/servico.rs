//! Fluxo do Modo mínimo (RN24d): listar, gerar o plano no backend (id opaco), confirmar, executar
//! pela elevação e só então dizer "aplicado", depois de reler o registro. A tela manda só ids da
//! lista fechada e, depois, o id do plano (D-035). Não para o serviço: o efeito vale após reiniciar.

use super::elevacao::{ElevadorMinimo, PedidoMinimo, Valor};
use super::itens::{self, EstadoItem, Grupo, ItemMinimo, Perfil, ServicoAnterior};
use crate::historico::db::Db;
use crate::otimizacoes::avancado::elevacao::ResultadoElevacao;
use crate::otimizacoes::avancado::itens::{Acao, RegistroMaquina, so_windows};
use crate::otimizacoes::avancado::servico::{TOLERANCIA_BOOT_SEGUNDOS, VALIDADE_PLANO_SEGUNDOS, novo_id};
use crate::otimizacoes::registro::{self, EstadoRegistro, TipoRegistro, travar};
use crate::otimizacoes::tipos::So;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Fase {
    #[default]
    Ocioso,
    /// O UAC está aberto; a tela mostra a espera e trava o resto
    AguardandoPermissao,
}

#[derive(Debug, Clone)]
pub struct Plano {
    pub id: String,
    pub acao: Acao,
    pub itens: Vec<ItemMinimo>,
    pub criado_em: i64,
    /// Nasce falso: só `confirmar_plano` muda (a caixa com "Cancelar" como padrão, RN24d.3)
    pub confirmado: bool,
}

pub type Planos = Mutex<HashMap<String, Plano>>;

pub struct Contexto<'a> {
    pub reg: &'a dyn RegistroMaquina,
    pub elevador: &'a dyn ElevadorMinimo,
    pub db: &'a Mutex<Db>,
    pub planos: &'a Planos,
    pub fase: &'a Mutex<Fase>,
    pub so: So,
    pub agora: i64,
    /// Horário (segundos desde 1970) em que o sistema iniciou
    pub boot_atual: i64,
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível gravar o registro: {e}")
}

fn travar_mapa<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- Listar ----

#[derive(Debug, Clone, Serialize)]
pub struct ServicoVisivel {
    pub nome: &'static str,
    /// `Start` lido agora do registro; `None` = o serviço não existe nesta edição
    pub start: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemVisivel {
    pub item: ItemMinimo,
    pub grupo: Grupo,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub perde: &'static str,
    pub marcado_por_padrao: bool,
    pub estado: EstadoItem,
    pub servicos: Vec<ServicoVisivel>,
    pub erro_leitura: Option<String>,
    /// Há um registro desfazível deste item (aplicado por aqui)
    pub desfazivel: bool,
    /// Aplicado e ainda sem reiniciar o Windows ("vale após reiniciar")
    pub reinicio_pendente: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PerfilVisivel {
    pub perfil: Perfil,
    pub titulo: &'static str,
    pub itens: Vec<ItemMinimo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListaModoMinimo {
    pub disponivel: bool,
    pub motivo: Option<&'static str>,
    pub itens: Vec<ItemVisivel>,
    pub perfis: Vec<PerfilVisivel>,
    /// Algum item já aplicado que o Desfazer pode restaurar
    pub ha_item_aplicado: bool,
    pub reinicio_pendente: bool,
    pub fase: Fase,
}

pub fn listar(ctx: &Contexto) -> ListaModoMinimo {
    let fase = *travar_mapa(ctx.fase);
    let perfis = Perfil::TODOS.iter().map(|p| PerfilVisivel { perfil: *p, titulo: p.titulo(), itens: p.itens() }).collect();
    // Fora do Windows: "indisponível" sem erro e sem tocar em nada
    if let Err(motivo) = so_windows(ctx.so) {
        return ListaModoMinimo { disponivel: false, motivo: Some(motivo), itens: vec![], perfis, ha_item_aplicado: false, reinicio_pendente: false, fase };
    }
    let itens: Vec<ItemVisivel> = itens::DEFINICOES.iter().map(|d| item_visivel(ctx, d)).collect();
    let ha_item_aplicado = itens.iter().any(|i| i.desfazivel);
    let reinicio_pendente = itens.iter().any(|i| i.reinicio_pendente);
    ListaModoMinimo { disponivel: true, motivo: None, itens, perfis, ha_item_aplicado, reinicio_pendente, fase }
}

/// Registro a usar no Desfazer: só se o item ainda está desligado (ou ficou pela metade, `pendente`)
fn registro_desfazivel(ctx: &Contexto, item: ItemMinimo, estado: EstadoItem) -> Option<registro::Registro> {
    let r = registro::ultimo_desfazivel_de(&travar(ctx.db), TipoRegistro::ModoMinimo, item.texto()).ok().flatten()?;
    (matches!(estado, EstadoItem::Desligado | EstadoItem::Parcial) || r.estado == EstadoRegistro::Pendente).then_some(r)
}

fn item_visivel(ctx: &Contexto, def: &'static itens::Definicao) -> ItemVisivel {
    let (leituras, erro_leitura) = match itens::ler_item(ctx.reg, def) {
        Ok(l) => (l, None),
        Err(e) => (vec![], Some(e)),
    };
    let estado = itens::estado_item(&leituras);
    let registro = registro_desfazivel(ctx, def.item, estado);
    let reinicio_pendente = registro.as_ref().is_some_and(|r| {
        r.estado == EstadoRegistro::Aplicado
            && registro::boot_do_registro(&travar(ctx.db), r.id).ok().flatten().is_some_and(|b| ctx.boot_atual <= b + TOLERANCIA_BOOT_SEGUNDOS)
    });
    ItemVisivel {
        item: def.item,
        grupo: def.grupo,
        titulo: def.titulo,
        descricao: def.descricao,
        perde: def.perde,
        marcado_por_padrao: def.marcado_por_padrao(),
        estado,
        servicos: leituras.iter().map(|l| ServicoVisivel { nome: l.nome, start: l.start }).collect(),
        erro_leitura,
        desfazivel: registro.is_some(),
        reinicio_pendente,
    }
}

// ---- Plano ----

#[derive(Debug, Clone, Serialize)]
pub struct ItemDoPlano {
    pub item: ItemMinimo,
    pub titulo: &'static str,
    /// O que o usuário perde (só no Aplicar)
    pub perde: Option<&'static str>,
    /// Serviços que mudam de fato (os já desligados ou ausentes não entram)
    pub servicos: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanoVisivel {
    /// Id opaco: é só isto que a tela devolve para confirmar e executar
    pub id: String,
    pub acao: Acao,
    pub itens: Vec<ItemDoPlano>,
    /// Sempre verdadeiro: o serviço não é parado na hora (RN24d.3)
    pub vale_apos_reiniciar: bool,
    pub confirmado: bool,
}

/// O que cada item tem a fazer no Aplicar, na ordem canônica; item sem serviço a desligar sai
fn conferir_aplicar(ctx: &Contexto, itens: &[ItemMinimo]) -> Result<Vec<(ItemMinimo, Vec<ServicoAnterior>)>, String> {
    let mut alvo = vec![];
    for item in ItemMinimo::TODOS.into_iter().filter(|i| itens.contains(i)) {
        let leituras = itens::ler_item(ctx.reg, itens::definicao(item)).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
        let servicos = itens::a_desligar(&leituras)?;
        if !servicos.is_empty() {
            alvo.push((item, servicos));
        }
    }
    if alvo.is_empty() {
        return Err("Nada a desligar: os itens escolhidos já estão desligados ou não existem neste Windows.".into());
    }
    Ok(alvo)
}

fn guardar_plano(ctx: &Contexto, acao: Acao, itens: Vec<ItemMinimo>) -> Plano {
    let plano = Plano { id: novo_id(), acao, itens, criado_em: ctx.agora, confirmado: false };
    let mut mapa = travar_mapa(ctx.planos);
    // Plano velho ou da mesma ação deixa de valer: o mapa fica pequeno
    mapa.retain(|_, p| ctx.agora - p.criado_em <= VALIDADE_PLANO_SEGUNDOS && p.acao != acao);
    mapa.insert(plano.id.clone(), plano.clone());
    plano
}

fn visivel(plano: &Plano, itens: Vec<ItemDoPlano>) -> PlanoVisivel {
    PlanoVisivel { id: plano.id.clone(), acao: plano.acao, itens, vale_apos_reiniciar: true, confirmado: plano.confirmado }
}

pub fn planejar_aplicar(ctx: &Contexto, itens: &[ItemMinimo]) -> Result<PlanoVisivel, String> {
    so_windows(ctx.so)?;
    if itens.is_empty() {
        return Err("Escolha ao menos um item.".into());
    }
    let alvo = conferir_aplicar(ctx, itens)?;
    let plano = guardar_plano(ctx, Acao::Aplicar, alvo.iter().map(|(i, _)| *i).collect());
    let do_plano = alvo
        .into_iter()
        .map(|(item, s)| {
            let d = itens::definicao(item);
            ItemDoPlano { item, titulo: d.titulo, perde: Some(d.perde), servicos: s.into_iter().map(|x| x.servico).collect() }
        })
        .collect();
    Ok(visivel(&plano, do_plano))
}

/// Um item por registro desfazível: o Desfazer restaura tudo o que o app aplicou, com um só UAC
fn registros_para_desfazer(ctx: &Contexto) -> Result<Vec<(ItemMinimo, registro::Registro)>, String> {
    let mut v = vec![];
    for item in ItemMinimo::TODOS {
        let leituras = itens::ler_item(ctx.reg, itens::definicao(item)).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
        if let Some(r) = registro_desfazivel(ctx, item, itens::estado_item(&leituras)) {
            v.push((item, r));
        }
    }
    Ok(v)
}

pub fn planejar_desfazer(ctx: &Contexto) -> Result<PlanoVisivel, String> {
    so_windows(ctx.so)?;
    let regs = registros_para_desfazer(ctx)?;
    if regs.is_empty() {
        return Err("Não há o que desfazer (o app guarda por 30 dias).".into());
    }
    let plano = guardar_plano(ctx, Acao::Desfazer, regs.iter().map(|(i, _)| *i).collect());
    let do_plano = regs
        .iter()
        .map(|(item, r)| {
            let guardados: Vec<ServicoAnterior> = serde_json::from_str(&r.anterior).unwrap_or_default();
            ItemDoPlano { item: *item, titulo: itens::definicao(*item).titulo, perde: None, servicos: guardados.into_iter().map(|g| g.servico).collect() }
        })
        .collect();
    Ok(visivel(&plano, do_plano))
}

/// A confirmação (caixa com "Cancelar" como padrão): sem ela o plano não executa
pub fn confirmar_plano(ctx: &Contexto, id: &str) -> Result<(), String> {
    let mut mapa = travar_mapa(ctx.planos);
    let plano = mapa.get_mut(id).ok_or("Esse plano não existe mais. Peça a ação de novo.")?;
    if ctx.agora - plano.criado_em > VALIDADE_PLANO_SEGUNDOS {
        mapa.remove(id);
        return Err("Esse plano expirou. Peça a ação de novo.".into());
    }
    plano.confirmado = true;
    Ok(())
}

// ---- Executar ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoAcao {
    Aplicado,
    Desfeito,
    /// Parte dos itens confirmou, parte não
    Parcial,
    /// UAC recusado: nada mudou
    Negado,
    Falhou,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoItem {
    pub item: ItemMinimo,
    pub estado: EstadoAcao,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoAcao {
    pub acao: Acao,
    pub estado: EstadoAcao,
    pub itens: Vec<ResultadoItem>,
    pub vale_apos_reiniciar: bool,
    pub motivo: Option<String>,
}

/// Marca a fase de espera e a solta ao sair de escopo; recusa se já há outra em andamento
struct EmEspera<'a>(&'a Mutex<Fase>);

impl<'a> EmEspera<'a> {
    fn comecar(fase: &'a Mutex<Fase>) -> Result<Self, String> {
        let mut f = travar_mapa(fase);
        if *f != Fase::Ocioso {
            return Err("Já existe uma ação do Modo mínimo esperando permissão. Espere terminar.".into());
        }
        *f = Fase::AguardandoPermissao;
        Ok(EmEspera(fase))
    }
}

impl Drop for EmEspera<'_> {
    fn drop(&mut self) {
        *travar_mapa(self.0) = Fase::Ocioso;
    }
}

pub fn executar(ctx: &Contexto, id: &str) -> Result<ResultadoAcao, String> {
    so_windows(ctx.so)?;
    // Primeiro a fase: uma segunda chamada durante o UAC volta aqui, sem gastar o plano
    if !travar_mapa(ctx.planos).contains_key(id) {
        return Err("Esse plano não existe mais. Peça a ação de novo.".into());
    }
    let _espera = EmEspera::comecar(ctx.fase)?;
    let plano = {
        let mut mapa = travar_mapa(ctx.planos);
        let p = mapa.get(id).cloned().ok_or("Esse plano não existe mais. Peça a ação de novo.")?;
        if ctx.agora - p.criado_em > VALIDADE_PLANO_SEGUNDOS {
            mapa.remove(id);
            return Err("Esse plano expirou. Peça a ação de novo.".into());
        }
        if !p.confirmado {
            return Err("Confirme a lista antes de continuar.".into());
        }
        // Uso único: a mesma ação não roda duas vezes com o mesmo plano
        mapa.remove(id);
        p
    };
    match plano.acao {
        Acao::Aplicar => executar_aplicar(ctx, &plano),
        Acao::Desfazer => executar_desfazer(ctx, &plano),
    }
}

fn pedir_elevacao(ctx: &Contexto, pedido: &PedidoMinimo) -> ResultadoElevacao {
    ctx.elevador.executar(pedido)
}

fn resultado(acao: Acao, itens: Vec<ResultadoItem>, motivo: Option<String>) -> ResultadoAcao {
    let certo = if acao == Acao::Aplicar { EstadoAcao::Aplicado } else { EstadoAcao::Desfeito };
    let confirmados = itens.iter().filter(|i| i.estado == certo).count();
    let estado = match (confirmados, itens.len()) {
        (n, t) if n == t && t > 0 => certo,
        (0, _) => EstadoAcao::Falhou,
        _ => EstadoAcao::Parcial,
    };
    let vale_apos_reiniciar = acao == Acao::Aplicar && confirmados > 0;
    ResultadoAcao { acao, estado, itens, vale_apos_reiniciar, motivo }
}

fn negado(acao: Acao, itens: &[ItemMinimo]) -> ResultadoAcao {
    let itens = itens.iter().map(|i| ResultadoItem { item: *i, estado: EstadoAcao::Negado }).collect();
    ResultadoAcao { acao, estado: EstadoAcao::Negado, itens, vale_apos_reiniciar: false, motivo: Some("Permissão negada. Nada foi alterado.".into()) }
}

fn mensagem_falha(erro: Option<String>, padrao: &str) -> String {
    match erro {
        Some(e) => format!("{e}. {padrao}"),
        None => padrao.to_string(),
    }
}

fn executar_aplicar(ctx: &Contexto, plano: &Plano) -> Result<ResultadoAcao, String> {
    let alvo = conferir_aplicar(ctx, &plano.itens)?;
    let lote = registro::novo_lote(&travar(ctx.db), ctx.agora, "modo_minimo").map_err(erro_db)?;
    // O valor anterior (Start e DelayedAutoStart) fica gravado ANTES de pedir o administrador (RN20)
    let mut ids = vec![];
    for (item, servicos) in &alvo {
        let json = serde_json::to_string(servicos).map_err(|e| e.to_string())?;
        ids.push(registro::gravar(&travar(ctx.db), ctx.agora, Some(lote), TipoRegistro::ModoMinimo, item.texto(), &json).map_err(erro_db)?);
    }
    let itens: Vec<ItemMinimo> = alvo.iter().map(|(i, _)| *i).collect();
    let pedido = PedidoMinimo::aplicar(&itens, &plano.id)?;
    let erro = match pedir_elevacao(ctx, &pedido) {
        ResultadoElevacao::Negado => {
            for rid in &ids {
                let _ = registro::marcar(&travar(ctx.db), *rid, EstadoRegistro::Falhou);
            }
            return Ok(negado(Acao::Aplicar, &itens));
        }
        ResultadoElevacao::Executado { erro } => erro,
        ResultadoElevacao::NaoIniciou(m) => Some(m),
    };
    // Só "aplicado" se a leitura confirmar (RN24d.3)
    let mut resultados = vec![];
    for ((item, servicos), rid) in alvo.iter().zip(&ids) {
        let estado = match itens::ler_item(ctx.reg, itens::definicao(*item)) {
            Ok(depois) if itens::estado_item(&depois) == EstadoItem::Desligado => {
                registro::marcar(&travar(ctx.db), *rid, EstadoRegistro::Aplicado).map_err(erro_db)?;
                registro::gravar_boot(&travar(ctx.db), *rid, ctx.boot_atual).map_err(erro_db)?;
                EstadoAcao::Aplicado
            }
            Ok(depois) if servicos.iter().all(|s| depois.iter().any(|l| l.nome == s.servico && l.start == Some(s.start))) => {
                // Nada mudou: não há o que desfazer
                let _ = registro::marcar(&travar(ctx.db), *rid, EstadoRegistro::Falhou);
                EstadoAcao::Falhou
            }
            // Ficou no meio do caminho (ou não deu para ler): o registro continua `pendente`, com Desfazer
            _ => EstadoAcao::Parcial,
        };
        resultados.push(ResultadoItem { item: *item, estado });
    }
    let ok = resultados.iter().all(|r| r.estado == EstadoAcao::Aplicado);
    let motivo = (!ok).then(|| mensagem_falha(erro, "O Windows não confirmou a alteração. O que ficou em parte pode ser restaurado pelo Desfazer."));
    Ok(resultado(Acao::Aplicar, resultados, motivo))
}

fn executar_desfazer(ctx: &Contexto, plano: &Plano) -> Result<ResultadoAcao, String> {
    let regs = registros_para_desfazer(ctx)?;
    if regs.is_empty() {
        return Err("Não há o que desfazer (o app guarda por 30 dias).".into());
    }
    // Valores guardados, conferidos contra a lista fechada de cada item (o JSON vem do banco)
    let mut guardados: Vec<(ItemMinimo, i64, Vec<ServicoAnterior>)> = vec![];
    for (item, r) in &regs {
        let g: Vec<ServicoAnterior> = serde_json::from_str(&r.anterior).map_err(|_| "O valor anterior guardado está ilegível.".to_string())?;
        for a in &g {
            itens::validar_anterior(itens::definicao(*item), a)?;
        }
        guardados.push((*item, r.id, g));
    }
    // Um valor por serviço dos itens, na ordem deles; `None` = o serviço não foi mexido
    let mut anteriores: Vec<Option<Valor>> = vec![];
    for (item, _, g) in &guardados {
        for nome in itens::definicao(*item).servicos {
            anteriores.push(g.iter().find(|a| a.servico == *nome).map(|a| Valor { start: a.start, delayed: a.delayed }));
        }
    }
    let itens_do_pedido: Vec<ItemMinimo> = guardados.iter().map(|(i, _, _)| *i).collect();
    let pedido = PedidoMinimo::desfazer(&itens_do_pedido, anteriores, &plano.id)?;
    let erro = match pedir_elevacao(ctx, &pedido) {
        ResultadoElevacao::Negado => return Ok(negado(Acao::Desfazer, &itens_do_pedido)),
        ResultadoElevacao::Executado { erro } => erro,
        ResultadoElevacao::NaoIniciou(m) => Some(m),
    };
    let mut resultados = vec![];
    for (item, rid, g) in &guardados {
        let estado = match itens::ler_item(ctx.reg, itens::definicao(*item)) {
            Ok(depois) if g.iter().all(|a| depois.iter().any(|l| l.nome == a.servico && l.start == Some(a.start) && l.delayed == a.delayed)) => {
                registro::marcar(&travar(ctx.db), *rid, EstadoRegistro::Desfeito).map_err(erro_db)?;
                EstadoAcao::Desfeito
            }
            // O registro segue desfazível: dá para tentar de novo
            _ => EstadoAcao::Falhou,
        };
        resultados.push(ResultadoItem { item: *item, estado });
    }
    let ok = resultados.iter().all(|r| r.estado == EstadoAcao::Desfeito);
    let motivo = (!ok).then(|| mensagem_falha(erro, "O Windows não confirmou a restauração. Tente o Desfazer de novo."));
    Ok(resultado(Acao::Desfazer, resultados, motivo))
}

#[cfg(test)]
mod tests {
    use super::super::elevacao::teste::{Comportamento, ElevadorFalso};
    use super::*;
    use crate::otimizacoes::ajustes::teste::db;
    use crate::otimizacoes::avancado::itens::teste::RegistroFalso;
    use itens::caminho_servico;
    use std::sync::Arc;

    struct Cen {
        reg: Arc<RegistroFalso>,
        el: ElevadorFalso,
        db: Mutex<Db>,
        planos: Planos,
        fase: Mutex<Fase>,
        so: So,
        agora: i64,
        boot: i64,
    }

    impl Cen {
        fn novo(c: Comportamento) -> Self {
            let reg = Arc::new(RegistroFalso::default());
            // Windows com os serviços como num sistema comum (PREMISSA de teste: valores típicos)
            for (nome, start, delayed) in [
                ("Fax", 3, None),
                ("DiagTrack", 2, None),
                ("WSearch", 2, Some(1)),
                ("Spooler", 2, None),
                ("bthserv", 3, None),
                ("XblAuthManager", 3, None),
                ("XblGameSave", 3, None),
                ("XboxNetApiSvc", 3, None),
            ] {
                reg.definir(&caminho_servico(nome), "Start", start);
                if let Some(d) = delayed {
                    reg.definir(&caminho_servico(nome), "DelayedAutoStart", d);
                }
            }
            Cen { el: ElevadorFalso::novo(reg.clone(), c), reg, db: db(), planos: Mutex::new(HashMap::new()), fase: Mutex::new(Fase::Ocioso), so: So::Windows, agora: 1_000, boot: 500 }
        }
        fn ctx(&self) -> Contexto<'_> {
            Contexto { reg: &*self.reg, elevador: &self.el, db: &self.db, planos: &self.planos, fase: &self.fase, so: self.so, agora: self.agora, boot_atual: self.boot }
        }
        fn start(&self, nome: &str) -> Option<u32> {
            self.reg.valor(&caminho_servico(nome), "Start")
        }
        fn delayed(&self, nome: &str) -> Option<u32> {
            self.reg.valor(&caminho_servico(nome), "DelayedAutoStart")
        }
        fn pedidos(&self) -> usize {
            self.el.pedidos.lock().unwrap().len()
        }
        fn aplicar(&self, itens: &[ItemMinimo]) -> Result<ResultadoAcao, String> {
            let p = planejar_aplicar(&self.ctx(), itens)?;
            confirmar_plano(&self.ctx(), &p.id)?;
            executar(&self.ctx(), &p.id)
        }
        fn desfazer(&self) -> Result<ResultadoAcao, String> {
            let p = planejar_desfazer(&self.ctx())?;
            confirmar_plano(&self.ctx(), &p.id)?;
            executar(&self.ctx(), &p.id)
        }
        fn estado_registro(&self, item: ItemMinimo) -> Option<EstadoRegistro> {
            registro::ultimo_desfazivel_de(&travar(&self.db), TipoRegistro::ModoMinimo, item.texto()).unwrap().map(|r| r.estado)
        }
    }

    use ItemMinimo::*;

    #[test]
    fn listar_mostra_o_start_atual_e_o_estado_de_cada_item() {
        let c = Cen::novo(Comportamento::Aprovado);
        let l = listar(&c.ctx());
        assert!(l.disponivel && l.motivo.is_none() && !l.ha_item_aplicado);
        assert_eq!(l.itens.len(), 11);
        let fax = &l.itens[0];
        assert_eq!((fax.item, fax.estado, fax.marcado_por_padrao), (Fax, EstadoItem::Ativo, true));
        assert_eq!((fax.servicos[0].nome, fax.servicos[0].start), ("Fax", Some(3)));
        let busca = l.itens.iter().find(|i| i.item == Busca).unwrap();
        assert!(!busca.marcado_por_padrao);
        // Serviço que não existe nesta edição
        let retail = l.itens.iter().find(|i| i.item == RetailDemo).unwrap();
        assert_eq!((retail.estado, retail.servicos[0].start), (EstadoItem::Indisponivel, None));
        assert_eq!(l.perfis.len(), 2);
    }

    #[test]
    fn fora_do_windows_a_leitura_devolve_indisponivel_sem_erro_e_sem_ler_nada() {
        let mut c = Cen::novo(Comportamento::Aprovado);
        c.so = So::MacOs;
        let l = listar(&c.ctx());
        assert!(!l.disponivel && l.motivo.is_some() && l.itens.is_empty());
        assert_eq!(l.perfis.len(), 2);
        assert!(planejar_aplicar(&c.ctx(), &[Fax]).is_err());
        assert!(planejar_desfazer(&c.ctx()).is_err());
        assert_eq!(c.pedidos(), 0);
    }

    #[test]
    fn plano_lista_o_que_desliga_e_o_que_se_perde_e_nasce_nao_confirmado() {
        let c = Cen::novo(Comportamento::Aprovado);
        // Dois itens, fora de ordem e repetido; RetailDemo não existe e entra sem erro
        let p = planejar_aplicar(&c.ctx(), &[Xbox, Fax, RetailDemo, Fax]).unwrap();
        assert!(!p.confirmado && p.vale_apos_reiniciar && p.acao == Acao::Aplicar);
        assert_eq!(p.itens.iter().map(|i| i.item).collect::<Vec<_>>(), vec![Fax, Xbox]);
        assert!(p.itens.iter().all(|i| i.perde.is_some_and(|t| !t.is_empty())));
        // Só os serviços que existem e vão mudar
        assert_eq!(p.itens[1].servicos, vec!["XblAuthManager", "XblGameSave", "XboxNetApiSvc"]);
        assert_eq!(p.id.len(), 32);
        assert_eq!(c.start("Fax"), Some(3), "planejar não muda nada");
        assert_eq!(c.pedidos(), 0);
    }

    #[test]
    fn plano_vazio_ou_sem_o_que_desligar_e_recusado() {
        let c = Cen::novo(Comportamento::Aprovado);
        assert!(planejar_aplicar(&c.ctx(), &[]).is_err());
        assert!(planejar_aplicar(&c.ctx(), &[RetailDemo]).unwrap_err().contains("Nada a desligar"));
        c.aplicar(&[Fax]).unwrap();
        assert!(planejar_aplicar(&c.ctx(), &[Fax]).unwrap_err().contains("Nada a desligar"));
    }

    #[test]
    fn plano_recusa_valor_atual_que_o_app_nao_saberia_restaurar() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("Fax"), "Start", 7);
        assert!(planejar_aplicar(&c.ctx(), &[Fax]).is_err());
    }

    #[test]
    fn sem_confirmar_nao_chama_o_uac_nem_gasta_o_plano() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax]).unwrap();
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("Confirme"));
        assert_eq!((c.pedidos(), c.start("Fax")), (0, Some(3)));
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        assert_eq!(executar(&c.ctx(), &p.id).unwrap().estado, EstadoAcao::Aplicado);
    }

    #[test]
    fn plano_e_de_uso_unico_expira_e_id_desconhecido_e_recusado() {
        let mut c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax]).unwrap();
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        executar(&c.ctx(), &p.id).unwrap();
        assert!(executar(&c.ctx(), &p.id).is_err(), "o plano foi gasto");
        assert!(executar(&c.ctx(), "00000000000000000000000000000000").is_err());
        assert!(confirmar_plano(&c.ctx(), "fax").is_err());
        let p = planejar_aplicar(&c.ctx(), &[DiagTrack]).unwrap();
        c.agora += VALIDADE_PLANO_SEGUNDOS + 1;
        assert!(confirmar_plano(&c.ctx(), &p.id).unwrap_err().contains("expirou"));
        assert_eq!(c.start("DiagTrack"), Some(2));
    }

    #[test]
    fn aplicar_muda_so_o_start_e_so_diz_aplicado_depois_de_reler() {
        let c = Cen::novo(Comportamento::Aprovado);
        let r = c.aplicar(&[Fax, Busca]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Aplicado);
        assert!(r.vale_apos_reiniciar && r.motivo.is_none());
        assert_eq!((c.start("Fax"), c.start("WSearch")), (Some(4), Some(4)));
        assert_eq!(c.delayed("WSearch"), Some(1), "o Aplicar não mexe no DelayedAutoStart");
        assert_eq!(c.start("DiagTrack"), Some(2), "o que não foi pedido não muda");
        assert_eq!(c.estado_registro(Fax), Some(EstadoRegistro::Aplicado));
        let l = listar(&c.ctx());
        assert!(l.ha_item_aplicado && l.reinicio_pendente);
        assert_eq!(l.itens.iter().find(|i| i.item == Busca).unwrap().estado, EstadoItem::Desligado);
        // Depois de reiniciar o Windows, deixa de ser "vale após reiniciar"
        let mut c2 = c;
        c2.boot += TOLERANCIA_BOOT_SEGUNDOS + 100;
        let l = listar(&c2.ctx());
        assert!(l.ha_item_aplicado && !l.reinicio_pendente);
    }

    #[test]
    fn se_a_releitura_diverge_nao_diz_aplicado_e_nao_oferece_desfazer() {
        let c = Cen::novo(Comportamento::NaoConfirma);
        let r = c.aplicar(&[Fax]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(!r.vale_apos_reiniciar && r.motivo.is_some());
        assert_eq!(c.start("Fax"), Some(3));
        assert_eq!(c.estado_registro(Fax), None, "nada mudou: não há o que desfazer");
        assert!(!listar(&c.ctx()).ha_item_aplicado);
    }

    #[test]
    fn falha_ao_escrever_diz_o_motivo_e_nada_muda() {
        let c = Cen::novo(Comportamento::FalhaAoEscrever);
        let r = c.aplicar(&[Fax, Impressao]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(r.motivo.unwrap().contains("acesso negado"));
        assert_eq!((c.start("Fax"), c.start("Spooler")), (Some(3), Some(2)));
    }

    #[test]
    fn processo_elevado_que_nao_abre_nao_muda_nada() {
        let c = Cen::novo(Comportamento::NaoAbre);
        let r = c.aplicar(&[Fax]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(r.motivo.unwrap().contains("PowerShell"));
        assert_eq!(c.start("Fax"), Some(3));
    }

    #[test]
    fn uac_negado_nao_muda_nada_e_nao_deixa_desfazer() {
        let c = Cen::novo(Comportamento::Negado);
        let escritas = *c.reg.escritas.lock().unwrap();
        let r = c.aplicar(&[Fax, DiagTrack]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Negado);
        assert!(r.itens.iter().all(|i| i.estado == EstadoAcao::Negado));
        assert!(r.motivo.unwrap().contains("Nada foi alterado") && !r.vale_apos_reiniciar);
        assert_eq!((c.start("Fax"), c.start("DiagTrack"), *c.reg.escritas.lock().unwrap()), (Some(3), Some(2), escritas));
        assert_eq!(c.estado_registro(Fax), None);
        // Ocioso de novo: dá para tentar outra vez
        assert_eq!(*c.fase.lock().unwrap(), Fase::Ocioso);
    }

    #[test]
    fn desfazer_restaura_start_e_delayed_anteriores() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Fax, Busca, Xbox]).unwrap();
        assert_eq!(c.start("WSearch"), Some(4));
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Desfeito);
        assert!(r.itens.iter().all(|i| i.estado == EstadoAcao::Desfeito) && !r.vale_apos_reiniciar);
        assert_eq!((c.start("Fax"), c.delayed("Fax")), (Some(3), None));
        assert_eq!((c.start("WSearch"), c.delayed("WSearch")), (Some(2), Some(1)));
        assert_eq!((c.start("XblAuthManager"), c.start("XblGameSave"), c.start("XboxNetApiSvc")), (Some(3), Some(3), Some(3)));
        assert_eq!(c.estado_registro(Fax), None, "desfeito não se desfaz de novo");
        assert!(planejar_desfazer(&c.ctx()).is_err());
    }

    #[test]
    fn desfazer_guarda_o_delayed_mesmo_que_o_aplicar_nao_o_tenha_mexido() {
        // Se algo mexer no DelayedAutoStart depois, o Desfazer devolve o valor de antes do Modo mínimo
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Busca]).unwrap();
        c.reg.definir(&caminho_servico("WSearch"), "DelayedAutoStart", 0);
        c.desfazer().unwrap();
        assert_eq!((c.start("WSearch"), c.delayed("WSearch")), (Some(2), Some(1)));
    }

    #[test]
    fn desfazer_com_uac_negado_nao_muda_nada_e_continua_desfazivel() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Fax]).unwrap();
        *c.el.comportamento.lock().unwrap() = Comportamento::Negado;
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Negado);
        assert_eq!(c.start("Fax"), Some(4));
        assert_eq!(c.estado_registro(Fax), Some(EstadoRegistro::Aplicado));
        *c.el.comportamento.lock().unwrap() = Comportamento::Aprovado;
        assert_eq!(c.desfazer().unwrap().estado, EstadoAcao::Desfeito);
        assert_eq!(c.start("Fax"), Some(3));
    }

    #[test]
    fn desfazer_que_nao_confirma_falha_e_segue_desfazivel() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Fax]).unwrap();
        *c.el.comportamento.lock().unwrap() = Comportamento::NaoConfirma;
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert_eq!((c.start("Fax"), c.estado_registro(Fax)), (Some(4), Some(EstadoRegistro::Aplicado)));
    }

    #[test]
    fn desfazer_recusa_registro_com_servico_fora_da_lista_ou_valor_invalido() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Fax]).unwrap();
        for json in [r#"[{"servico":"WinDefend","start":3,"delayed":null}]"#, r#"[{"servico":"Fax","start":9,"delayed":null}]"#, "lixo"] {
            registro::gravar(&travar(&c.db), 2_000, None, TipoRegistro::ModoMinimo, "fax", json).unwrap();
            let escritas = *c.reg.escritas.lock().unwrap();
            assert!(c.desfazer().is_err(), "{json}");
            assert_eq!((c.start("Fax"), *c.reg.escritas.lock().unwrap()), (Some(4), escritas));
            let r = registro::ultimo_desfazivel_de(&travar(&c.db), TipoRegistro::ModoMinimo, "fax").unwrap().unwrap();
            registro::marcar(&travar(&c.db), r.id, EstadoRegistro::Falhou).unwrap();
        }
    }

    #[test]
    fn segunda_acao_durante_a_espera_do_uac_e_recusada() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax]).unwrap();
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        let _espera = EmEspera::comecar(&c.fase).unwrap();
        assert_eq!(listar(&c.ctx()).fase, Fase::AguardandoPermissao);
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("esperando permissão"));
        assert_eq!(c.pedidos(), 0);
        drop(_espera);
        assert_eq!(executar(&c.ctx(), &p.id).unwrap().estado, EstadoAcao::Aplicado, "o plano não foi gasto pela recusa");
    }

    #[test]
    fn aplicado_cai_no_historico_de_otimizacoes_como_um_lote() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Fax, DiagTrack]).unwrap();
        let h = registro::historico(&travar(&c.db), c.agora).unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].itens.len(), 2);
    }

    #[test]
    fn plano_visivel_nao_expoe_caminho_de_registro() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax]).unwrap();
        let json = serde_json::to_string(&p).unwrap();
        for proibido in ["SYSTEM", "CurrentControlSet", "HKLM", "caminho"] {
            assert!(!json.contains(proibido), "{proibido}: {json}");
        }
    }
}
