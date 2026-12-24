//! Fluxo do Modo mínimo (RN24d): listar, gerar o plano no backend (id opaco), confirmar, executar
//! pela elevação e só então dizer "aplicado", depois de reler o registro. A tela manda só ids da
//! lista fechada, se quer juntar os serviços no mesmo `svchost.exe` (RN24d.6, D-082) e, depois, o
//! id do plano (D-035). No mesmo UAC o processo elevado para o serviço que roda (e, no Desfazer,
//! inicia o que rodava antes: D-085); aqui a releitura do estado decide o que a tela diz, por item:
//! "parado agora" só com STOPPED confirmado, senão "desligado; vale após reiniciar" com o motivo.

use super::elevacao::{ElevadorMinimo, Juntar, PedidoMinimo, Valor};
use super::servicos::{InicioConferido, ParadaConferida, ServicosWindows, conferir_inicio, conferir_parada, estava_rodando};
use super::itens::{self, EstadoItem, Grupo, ID_JUNTAR, ItemMinimo, LeituraServico, SPLIT_JUNTAR, SPLIT_NOME, ServicoAnterior, SplitAnterior, caminho_servico};
use crate::historico::db::Db;
use crate::otimizacoes::avancado::elevacao::ResultadoElevacao;
use crate::otimizacoes::avancado::itens::{Acao, RegistroMaquina, so_windows};
use crate::otimizacoes::avancado::servico::{TOLERANCIA_BOOT_SEGUNDOS, VALIDADE_PLANO_SEGUNDOS, novo_id};
use crate::otimizacoes::registro::{self, EstadoRegistro, TipoRegistro, travar};
use crate::otimizacoes::tipos::So;
use serde::Serialize;
use serde::de::DeserializeOwned;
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
    /// O plano inclui o `SvcHostSplitDisable` (juntar no Aplicar, restaurar no Desfazer)
    pub juntar: bool,
    /// Serviços do juntar que a confirmação mostrou (Aplicar); a execução só segue se a releitura der os mesmos
    pub servicos_juntar: Vec<String>,
    pub criado_em: i64,
    /// Nasce falso: só `confirmar_plano` muda (a caixa com "Cancelar" como padrão, RN24d.3)
    pub confirmado: bool,
}

pub type Planos = Mutex<HashMap<String, Plano>>;

pub struct Contexto<'a> {
    pub reg: &'a dyn RegistroMaquina,
    pub elevador: &'a dyn ElevadorMinimo,
    pub servicos: &'a dyn ServicosWindows,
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

// ---- Registros desfazíveis ----

fn desfaziveis(ctx: &Contexto, alvo: &str) -> Result<Vec<registro::Registro>, String> {
    registro::desfaziveis_de(&travar(ctx.db), TipoRegistro::ModoMinimo, alvo).map_err(|e| format!("Não foi possível ler o registro: {e}"))
}

/// Registros a usar no Desfazer do item: TODOS os desfazíveis (do mais novo ao mais antigo), só se o
/// item ainda está desligado (ou ficou pela metade, `pendente`)
fn registros_do_item(ctx: &Contexto, item: ItemMinimo, estado: EstadoItem) -> Result<Vec<registro::Registro>, String> {
    let regs = desfaziveis(ctx, item.texto())?;
    let vale = matches!(estado, EstadoItem::Desligado | EstadoItem::Parcial) || regs.iter().any(|r| r.estado == EstadoRegistro::Pendente);
    Ok(if vale { regs } else { vec![] })
}

/// Aplicado e ainda sem reiniciar o Windows ("vale após reiniciar")
fn reinicio_pendente(ctx: &Contexto, regs: &[registro::Registro]) -> bool {
    regs.iter().any(|r| {
        r.estado == EstadoRegistro::Aplicado
            && registro::boot_do_registro(&travar(ctx.db), r.id).ok().flatten().is_some_and(|b| ctx.boot_atual <= b + TOLERANCIA_BOOT_SEGUNDOS)
    })
}

/// Junta os valores guardados em vários registros do mesmo alvo (vêm do mais novo ao mais antigo):
/// para cada serviço vale o do registro mais novo, que é o valor de antes da última mudança feita
/// pelo app; o serviço que só aparece num registro mais antigo vem dele. Assim um Desfazer só
/// restaura tudo o que o Modo mínimo mexeu no item, mesmo aplicado em duas vezes
fn juntar_guardados<T: DeserializeOwned>(regs: &[registro::Registro], servico: fn(&T) -> &str) -> Result<Vec<T>, String> {
    let mut saida: Vec<T> = vec![];
    for r in regs {
        let g: Vec<T> = serde_json::from_str(&r.anterior).map_err(|_| "O valor anterior guardado está ilegível.".to_string())?;
        for a in g {
            if !saida.iter().any(|x| servico(x) == servico(&a)) {
                saida.push(a);
            }
        }
    }
    Ok(saida)
}

fn servico_start(a: &ServicoAnterior) -> &str {
    &a.servico
}

fn servico_split(a: &SplitAnterior) -> &str {
    &a.servico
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

/// O ajuste marcável de juntar os serviços no mesmo `svchost.exe` (RN24d.6); vem desmarcado
#[derive(Debug, Clone, Serialize)]
pub struct AjusteVisivel {
    pub id: &'static str,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub perde: &'static str,
    pub marcado_por_padrao: bool,
    /// Serviços da lista com `SvcHostSplitDisable` = 1 agora
    pub servicos_juntos: Vec<&'static str>,
    pub desfazivel: bool,
    pub reinicio_pendente: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListaModoMinimo {
    pub disponivel: bool,
    pub motivo: Option<&'static str>,
    pub itens: Vec<ItemVisivel>,
    /// `None` fora do Windows
    pub juntar: Option<AjusteVisivel>,
    /// Algum item (ou o juntar) já aplicado que o Desfazer pode restaurar
    pub ha_item_aplicado: bool,
    pub reinicio_pendente: bool,
    pub fase: Fase,
}

pub fn listar(ctx: &Contexto) -> ListaModoMinimo {
    let fase = *travar_mapa(ctx.fase);
    // Fora do Windows: "indisponível" sem erro e sem tocar em nada
    if let Err(motivo) = so_windows(ctx.so) {
        return ListaModoMinimo { disponivel: false, motivo: Some(motivo), itens: vec![], juntar: None, ha_item_aplicado: false, reinicio_pendente: false, fase };
    }
    let mut juntos = vec![];
    let itens: Vec<ItemVisivel> = itens::DEFINICOES
        .iter()
        .map(|d| {
            let lido = itens::ler_item(ctx.reg, d);
            if let Ok(l) = &lido {
                juntos.extend(l.iter().filter(|x| x.split == Some(SPLIT_JUNTAR)).map(|x| x.nome));
            }
            item_visivel(ctx, d, lido)
        })
        .collect();
    let regs_juntar = desfaziveis(ctx, ID_JUNTAR).unwrap_or_default();
    let juntar = AjusteVisivel {
        id: itens::JUNTAR.id,
        titulo: itens::JUNTAR.titulo,
        descricao: itens::JUNTAR.descricao,
        perde: itens::JUNTAR.perde,
        marcado_por_padrao: false,
        servicos_juntos: juntos,
        desfazivel: !regs_juntar.is_empty(),
        reinicio_pendente: reinicio_pendente(ctx, &regs_juntar),
    };
    let ha_item_aplicado = itens.iter().any(|i| i.desfazivel) || juntar.desfazivel;
    let reinicio = itens.iter().any(|i| i.reinicio_pendente) || juntar.reinicio_pendente;
    ListaModoMinimo { disponivel: true, motivo: None, itens, juntar: Some(juntar), ha_item_aplicado, reinicio_pendente: reinicio, fase }
}

fn item_visivel(ctx: &Contexto, def: &'static itens::Definicao, lido: Result<Vec<LeituraServico>, String>) -> ItemVisivel {
    let (leituras, erro_leitura) = match lido {
        Ok(l) => (l, None),
        Err(e) => (vec![], Some(e)),
    };
    let estado = itens::estado_item(&leituras);
    let regs = registros_do_item(ctx, def.item, estado).unwrap_or_default();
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
        desfazivel: !regs.is_empty(),
        reinicio_pendente: reinicio_pendente(ctx, &regs),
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
    /// Mexe no serviço agora, no mesmo UAC: no Aplicar, os que rodam e serão parados; no Desfazer, os que
    /// rodavam antes de aplicar e serão iniciados de novo
    pub mexe_agora: Vec<String>,
}

/// O `SvcHostSplitDisable` no plano: em que serviços ele é gravado (ou restaurado)
#[derive(Debug, Clone, Serialize)]
pub struct JuntarDoPlano {
    pub titulo: &'static str,
    /// O que o usuário perde (só no Aplicar)
    pub perde: Option<&'static str>,
    pub servicos: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanoVisivel {
    /// Id opaco: é só isto que a tela devolve para confirmar e executar
    pub id: String,
    pub acao: Acao,
    pub itens: Vec<ItemDoPlano>,
    pub juntar: Option<JuntarDoPlano>,
    /// O plano inclui o `SvcHostSplitDisable`, que só vale após reiniciar (RN24d.3). Os serviços dos
    /// itens são parados na hora; o que não parar fica "vale após reiniciar" no resultado de cada item
    pub vale_apos_reiniciar: bool,
    pub confirmado: bool,
}

/// O que o Aplicar vai mexer, na ordem canônica
struct Alvo {
    desligar: Vec<(ItemMinimo, Vec<ServicoAnterior>)>,
    /// Itens não pedidos cujos serviços ligados recebem `SvcHostSplitDisable` = 1
    juntar: Vec<(ItemMinimo, Vec<SplitAnterior>)>,
}

impl Alvo {
    fn itens_desligar(&self) -> Vec<ItemMinimo> {
        self.desligar.iter().map(|(i, _)| *i).collect()
    }
    fn itens_juntar(&self) -> Vec<ItemMinimo> {
        self.juntar.iter().map(|(i, _)| *i).collect()
    }
    fn servicos_juntar(&self) -> Vec<SplitAnterior> {
        self.juntar.iter().flat_map(|(_, s)| s.iter().cloned()).collect()
    }
    fn nomes_juntar(&self) -> Vec<String> {
        self.juntar.iter().flat_map(|(_, s)| s.iter().map(|x| x.servico.clone())).collect()
    }
}

/// Item pedido: desliga o que ainda não está desligado. Com `juntar`, os itens NÃO pedidos juntam
/// os serviços que continuam ligados (o item que vai ser desligado nunca é juntado)
fn conferir_aplicar(ctx: &Contexto, itens: &[ItemMinimo], juntar: bool) -> Result<Alvo, String> {
    let mut alvo = Alvo { desligar: vec![], juntar: vec![] };
    for item in ItemMinimo::TODOS {
        let pedido = itens.contains(&item);
        if !pedido && !juntar {
            continue;
        }
        let leituras = itens::ler_item(ctx.reg, itens::definicao(item)).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
        if pedido {
            let mut servicos = itens::a_desligar(&leituras)?;
            // Guardado junto do valor anterior: o Desfazer só inicia de volta o que rodava (D-085)
            for s in &mut servicos {
                s.rodava = ctx.servicos.estado(&s.servico).is_ok_and(estava_rodando);
            }
            if !servicos.is_empty() {
                alvo.desligar.push((item, servicos));
            }
        } else {
            let servicos = itens::a_juntar(&leituras)?;
            if !servicos.is_empty() {
                alvo.juntar.push((item, servicos));
            }
        }
    }
    if alvo.desligar.is_empty() && alvo.juntar.is_empty() {
        return Err(if juntar {
            "Nada a fazer: os itens escolhidos já estão desligados ou não existem neste Windows, e os serviços da lista que seguem ligados já estão juntos.".into()
        } else {
            "Nada a desligar: os itens escolhidos já estão desligados ou não existem neste Windows.".into()
        });
    }
    Ok(alvo)
}

fn guardar_plano(ctx: &Contexto, acao: Acao, itens: Vec<ItemMinimo>, juntar: bool, servicos_juntar: Vec<String>) -> Plano {
    let plano = Plano { id: novo_id(), acao, itens, juntar, servicos_juntar, criado_em: ctx.agora, confirmado: false };
    let mut mapa = travar_mapa(ctx.planos);
    // Plano velho ou da mesma ação deixa de valer: o mapa fica pequeno
    mapa.retain(|_, p| ctx.agora - p.criado_em <= VALIDADE_PLANO_SEGUNDOS && p.acao != acao);
    mapa.insert(plano.id.clone(), plano.clone());
    plano
}

fn visivel(plano: &Plano, itens: Vec<ItemDoPlano>, juntar: Option<JuntarDoPlano>) -> PlanoVisivel {
    let vale_apos_reiniciar = juntar.is_some();
    PlanoVisivel { id: plano.id.clone(), acao: plano.acao, itens, juntar, vale_apos_reiniciar, confirmado: plano.confirmado }
}

/// `juntar` = o usuário marcou o ajuste do `SvcHostSplitDisable` (desmarcado por padrão)
pub fn planejar_aplicar(ctx: &Contexto, itens: &[ItemMinimo], juntar: bool) -> Result<PlanoVisivel, String> {
    so_windows(ctx.so)?;
    if itens.is_empty() && !juntar {
        return Err("Escolha ao menos um item.".into());
    }
    let alvo = conferir_aplicar(ctx, itens, juntar)?;
    let a_juntar = alvo.nomes_juntar();
    let plano = guardar_plano(ctx, Acao::Aplicar, alvo.itens_desligar(), !alvo.juntar.is_empty(), a_juntar.clone());
    let do_juntar = (!alvo.juntar.is_empty()).then_some(JuntarDoPlano { titulo: itens::JUNTAR.titulo, perde: Some(itens::JUNTAR.perde), servicos: a_juntar });
    let do_plano = alvo
        .desligar
        .into_iter()
        .map(|(item, s)| {
            let d = itens::definicao(item);
            let mexe_agora = s.iter().filter(|x| x.rodava).map(|x| x.servico.clone()).collect();
            ItemDoPlano { item, titulo: d.titulo, perde: Some(d.perde), servicos: s.into_iter().map(|x| x.servico).collect(), mexe_agora }
        })
        .collect();
    Ok(visivel(&plano, do_plano, do_juntar))
}

/// Tudo o que o Desfazer restaura, com um só UAC
struct ParaDesfazer {
    itens: Vec<(ItemMinimo, Vec<registro::Registro>)>,
    juntar: Vec<registro::Registro>,
}

fn registros_para_desfazer(ctx: &Contexto) -> Result<ParaDesfazer, String> {
    let mut itens = vec![];
    for item in ItemMinimo::TODOS {
        let leituras = itens::ler_item(ctx.reg, itens::definicao(item)).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
        let regs = registros_do_item(ctx, item, itens::estado_item(&leituras))?;
        if !regs.is_empty() {
            itens.push((item, regs));
        }
    }
    let p = ParaDesfazer { itens, juntar: desfaziveis(ctx, ID_JUNTAR)? };
    if p.itens.is_empty() && p.juntar.is_empty() {
        return Err("Não há o que desfazer (o app guarda por 30 dias).".into());
    }
    Ok(p)
}

pub fn planejar_desfazer(ctx: &Contexto) -> Result<PlanoVisivel, String> {
    so_windows(ctx.so)?;
    let p = registros_para_desfazer(ctx)?;
    let plano = guardar_plano(ctx, Acao::Desfazer, p.itens.iter().map(|(i, _)| *i).collect(), !p.juntar.is_empty(), vec![]);
    let mut do_plano = vec![];
    for (item, regs) in &p.itens {
        let guardados = juntar_guardados(regs, servico_start)?;
        let mexe_agora = guardados.iter().filter(|g| g.rodava).map(|g| g.servico.clone()).collect();
        do_plano.push(ItemDoPlano { item: *item, titulo: itens::definicao(*item).titulo, perde: None, servicos: guardados.into_iter().map(|g| g.servico).collect(), mexe_agora });
    }
    let do_juntar = if p.juntar.is_empty() {
        None
    } else {
        let guardados = juntar_guardados(&p.juntar, servico_split)?;
        Some(JuntarDoPlano { titulo: itens::JUNTAR.titulo, perde: None, servicos: guardados.into_iter().map(|g| g.servico).collect() })
    };
    Ok(visivel(&plano, do_plano, do_juntar))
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
    /// O que a releitura do estado dos serviços confirmou (só quando o item foi aplicado ou desfeito)
    pub efeito: Option<EfeitoAgora>,
    /// Este item só vale após reiniciar o Windows (algum serviço não parou)
    pub vale_apos_reiniciar: bool,
    /// Por que um serviço não parou (ou não iniciou), com os nomes
    pub motivo: Option<String>,
}

impl ResultadoItem {
    fn sem_efeito(item: ItemMinimo, estado: EstadoAcao) -> Self {
        ResultadoItem { item, estado, efeito: None, vale_apos_reiniciar: false, motivo: None }
    }
}

/// O que aconteceu com os serviços do item na hora (D-085)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EfeitoAgora {
    /// Aplicar: o serviço rodava e a leitura confirmou STOPPED
    ParadoAgora,
    /// Aplicar: nenhum serviço do item rodava
    JaParado,
    /// Aplicar: algum serviço não parou; o `Start` ficou desligado e vale após reiniciar
    ValeAposReiniciar,
    /// Desfazer: o que rodava antes voltou a rodar
    Reiniciado,
    /// Desfazer: o `Start` foi restaurado, mas algum serviço que rodava antes não iniciou
    NaoReiniciado,
    /// Desfazer: nenhum serviço do item rodava antes de aplicar
    SemInicio,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoAcao {
    pub acao: Acao,
    pub estado: EstadoAcao,
    pub itens: Vec<ResultadoItem>,
    /// Resultado do `SvcHostSplitDisable`, se estava no plano
    pub juntar: Option<EstadoAcao>,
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

fn resultado(acao: Acao, itens: Vec<ResultadoItem>, juntar: Option<EstadoAcao>, motivo: Option<String>) -> ResultadoAcao {
    let certo = if acao == Acao::Aplicar { EstadoAcao::Aplicado } else { EstadoAcao::Desfeito };
    let estados: Vec<EstadoAcao> = itens.iter().map(|i| i.estado).chain(juntar).collect();
    let confirmados = estados.iter().filter(|e| **e == certo).count();
    let estado = match (confirmados, estados.len()) {
        (n, t) if n == t && t > 0 => certo,
        (0, _) => EstadoAcao::Falhou,
        _ => EstadoAcao::Parcial,
    };
    // Por item (D-085): o que só vale após reiniciar é o item que não parou e o `svchost` juntado
    let vale_apos_reiniciar = acao == Acao::Aplicar && (itens.iter().any(|i| i.vale_apos_reiniciar) || juntar == Some(EstadoAcao::Aplicado));
    ResultadoAcao { acao, estado, itens, juntar, vale_apos_reiniciar, motivo }
}

fn negado(acao: Acao, itens: &[ItemMinimo], juntar: bool) -> ResultadoAcao {
    let itens = itens.iter().map(|i| ResultadoItem::sem_efeito(*i, EstadoAcao::Negado)).collect();
    ResultadoAcao {
        acao,
        estado: EstadoAcao::Negado,
        itens,
        juntar: juntar.then_some(EstadoAcao::Negado),
        vale_apos_reiniciar: false,
        motivo: Some("Permissão negada. Nada foi alterado.".into()),
    }
}

fn mensagem_falha(erro: Option<String>, padrao: &str) -> String {
    match erro {
        Some(e) => format!("{e}. {padrao}"),
        None => padrao.to_string(),
    }
}

/// Registro gravado mas nunca aplicado: vira `falhou` (não oferece Desfazer)
fn marcar_falhou(ctx: &Contexto, ids: &[i64]) {
    for rid in ids {
        let _ = registro::marcar(&travar(ctx.db), *rid, EstadoRegistro::Falhou);
    }
}

fn marcar_todos(ctx: &Contexto, ids: &[i64], estado: EstadoRegistro) -> Result<(), String> {
    for rid in ids {
        registro::marcar(&travar(ctx.db), *rid, estado).map_err(erro_db)?;
    }
    Ok(())
}

/// Grava o valor anterior de cada item (e do juntar, num registro só) ANTES de pedir o
/// administrador (RN20). Os ids vão para `ids` conforme são gravados
fn gravar_anteriores(ctx: &Contexto, lote: i64, alvo: &Alvo, ids: &mut Vec<i64>) -> Result<(), String> {
    for (item, servicos) in &alvo.desligar {
        let json = serde_json::to_string(servicos).map_err(|e| e.to_string())?;
        ids.push(registro::gravar(&travar(ctx.db), ctx.agora, Some(lote), TipoRegistro::ModoMinimo, item.texto(), &json).map_err(erro_db)?);
    }
    if !alvo.juntar.is_empty() {
        let json = serde_json::to_string(&alvo.servicos_juntar()).map_err(|e| e.to_string())?;
        ids.push(registro::gravar(&travar(ctx.db), ctx.agora, Some(lote), TipoRegistro::ModoMinimo, ID_JUNTAR, &json).map_err(erro_db)?);
    }
    Ok(())
}

fn existe_servico(ctx: &Contexto, servico: &str) -> Result<bool, String> {
    Ok(ctx.reg.ler(&caminho_servico(servico), "Start")?.is_some())
}

fn ler_split(ctx: &Contexto, servico: &str) -> Result<Option<u32>, String> {
    ctx.reg.ler(&caminho_servico(servico), SPLIT_NOME)
}

fn executar_aplicar(ctx: &Contexto, plano: &Plano) -> Result<ResultadoAcao, String> {
    let alvo = conferir_aplicar(ctx, &plano.itens, plano.juntar)?;
    // O que o usuário confirmou é o que vale: se o estado mudou desde a confirmação, não grava em serviço que ele não viu
    if alvo.nomes_juntar() != plano.servicos_juntar {
        return Err("Os serviços a juntar mudaram desde a confirmação. Nada foi alterado; peça a ação de novo.".into());
    }
    let lote = registro::novo_lote(&travar(ctx.db), ctx.agora, "modo_minimo").map_err(erro_db)?;
    let itens = alvo.itens_desligar();
    // Se uma gravação falhar no meio, ou o pedido for recusado antes do UAC, os registros já
    // gravados viram `falhou`: nada foi aplicado e não pode aparecer como desfazível
    let mut ids = vec![];
    let pedido = match gravar_anteriores(ctx, lote, &alvo, &mut ids).and_then(|()| PedidoMinimo::aplicar_juntando(&itens, &alvo.itens_juntar(), &plano.id)) {
        Ok(p) => p,
        Err(e) => {
            marcar_falhou(ctx, &ids);
            return Err(e);
        }
    };
    let id_juntar = (!alvo.juntar.is_empty()).then(|| ids[alvo.desligar.len()]);
    let erro = match pedir_elevacao(ctx, &pedido) {
        ResultadoElevacao::Negado => {
            marcar_falhou(ctx, &ids);
            return Ok(negado(Acao::Aplicar, &itens, id_juntar.is_some()));
        }
        ResultadoElevacao::Executado { erro } => erro,
        ResultadoElevacao::NaoIniciou(m) => Some(m),
    };
    // Só "aplicado" se a leitura confirmar (RN24d.3)
    let mut resultados = vec![];
    for ((item, servicos), rid) in alvo.desligar.iter().zip(&ids) {
        let mut efeito = None;
        let mut motivo_item = None;
        let estado = match itens::ler_item(ctx.reg, itens::definicao(*item)) {
            Ok(depois) if itens::estado_item(&depois) == EstadoItem::Desligado => {
                registro::marcar(&travar(ctx.db), *rid, EstadoRegistro::Aplicado).map_err(erro_db)?;
                // Reler o estado: só "parado agora" com STOPPED confirmado (D-085)
                let lidos: Vec<_> = servicos.iter().map(|s| (s.servico.clone(), s.rodava, ctx.servicos.estado(&s.servico))).collect();
                efeito = Some(match conferir_parada(&lidos) {
                    ParadaConferida::ParadoAgora => EfeitoAgora::ParadoAgora,
                    ParadaConferida::JaParado => EfeitoAgora::JaParado,
                    ParadaConferida::NaoParou(nomes) => {
                        motivo_item = Some(format!("Não parou agora: {}. O item fica desligado e vale após reiniciar o Windows.", nomes.join(", ")));
                        // Só o que ainda precisa de reinício entra no aviso "vale após reiniciar"
                        registro::gravar_boot(&travar(ctx.db), *rid, ctx.boot_atual).map_err(erro_db)?;
                        EfeitoAgora::ValeAposReiniciar
                    }
                });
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
        resultados.push(ResultadoItem { item: *item, estado, vale_apos_reiniciar: efeito == Some(EfeitoAgora::ValeAposReiniciar), efeito, motivo: motivo_item });
    }
    let juntar = match id_juntar {
        None => None,
        Some(rid) => {
            let servicos = alvo.servicos_juntar();
            let lidos: Result<Vec<Option<u32>>, String> = servicos.iter().map(|a| ler_split(ctx, &a.servico)).collect();
            Some(match lidos {
                Ok(l) if l.iter().all(|v| *v == Some(SPLIT_JUNTAR)) => {
                    registro::marcar(&travar(ctx.db), rid, EstadoRegistro::Aplicado).map_err(erro_db)?;
                    registro::gravar_boot(&travar(ctx.db), rid, ctx.boot_atual).map_err(erro_db)?;
                    EstadoAcao::Aplicado
                }
                Ok(l) if l.iter().zip(&servicos).all(|(v, a)| *v == a.valor) => {
                    let _ = registro::marcar(&travar(ctx.db), rid, EstadoRegistro::Falhou);
                    EstadoAcao::Falhou
                }
                _ => EstadoAcao::Parcial,
            })
        }
    };
    let ok = resultados.iter().all(|r| r.estado == EstadoAcao::Aplicado) && juntar.is_none_or(|j| j == EstadoAcao::Aplicado);
    let motivo = (!ok).then(|| mensagem_falha(erro, "O Windows não confirmou a alteração. O que ficou em parte pode ser restaurado pelo Desfazer."));
    Ok(resultado(Acao::Aplicar, resultados, juntar, motivo))
}

fn executar_desfazer(ctx: &Contexto, plano: &Plano) -> Result<ResultadoAcao, String> {
    let p = registros_para_desfazer(ctx)?;
    // Valores guardados (todos os registros desfazíveis do item), conferidos contra a lista fechada
    // de cada item (o JSON vem do banco)
    let mut guardados: Vec<(ItemMinimo, Vec<i64>, Vec<ServicoAnterior>)> = vec![];
    for (item, regs) in &p.itens {
        let g = juntar_guardados(regs, servico_start)?;
        for a in &g {
            itens::validar_anterior(itens::definicao(*item), a)?;
        }
        guardados.push((*item, regs.iter().map(|r| r.id).collect(), g));
    }
    let split = juntar_guardados(&p.juntar, servico_split)?;
    let mut com_split = vec![];
    for a in &split {
        com_split.push(itens::validar_split_anterior(a)?.0);
    }
    let itens_juntar: Vec<ItemMinimo> = ItemMinimo::TODOS.into_iter().filter(|i| com_split.contains(i)).collect();
    let ids_juntar: Vec<i64> = p.juntar.iter().map(|r| r.id).collect();
    // Um valor por serviço dos itens, na ordem deles; `None` = o serviço não foi mexido
    let mut anteriores: Vec<Option<Valor>> = vec![];
    for (item, _, g) in &guardados {
        for nome in itens::definicao(*item).servicos {
            anteriores.push(g.iter().find(|a| a.servico == *nome).map(|a| Valor { start: a.start, delayed: a.delayed, rodava: a.rodava }));
        }
    }
    let juntar = (!itens_juntar.is_empty()).then(|| {
        let valores = itens_juntar
            .iter()
            .flat_map(|i| itens::definicao(*i).servicos.iter())
            .map(|nome| split.iter().find(|a| a.servico == *nome).map(|a| a.valor))
            .collect();
        Juntar { itens: itens_juntar.clone(), anteriores: Some(valores) }
    });
    let tem_juntar = juntar.is_some();
    let itens_do_pedido: Vec<ItemMinimo> = guardados.iter().map(|(i, _, _)| *i).collect();
    let pedido = PedidoMinimo::desfazer_juntando(&itens_do_pedido, anteriores, juntar, &plano.id)?;
    let erro = match pedir_elevacao(ctx, &pedido) {
        ResultadoElevacao::Negado => return Ok(negado(Acao::Desfazer, &itens_do_pedido, tem_juntar)),
        ResultadoElevacao::Executado { erro } => erro,
        ResultadoElevacao::NaoIniciou(m) => Some(m),
    };
    let mut resultados = vec![];
    for (item, rids, g) in &guardados {
        let estado = match itens::ler_item(ctx.reg, itens::definicao(*item)) {
            // Serviço que sumiu do Windows (`start` None) foi pulado pelo Desfazer: não conta como falha
            Ok(depois) if g.iter().all(|a| depois.iter().any(|l| l.nome == a.servico && (l.start.is_none() || (l.start == Some(a.start) && l.delayed == a.delayed)))) => {
                // Todos os registros do item: o Desfazer restaurou o que cada um guardou
                marcar_todos(ctx, rids, EstadoRegistro::Desfeito)?;
                EstadoAcao::Desfeito
            }
            // Os registros seguem desfazíveis: dá para tentar de novo
            _ => EstadoAcao::Falhou,
        };
        let (efeito, motivo_item) = if estado == EstadoAcao::Desfeito {
            let lidos: Vec<_> = g.iter().map(|a| (a.servico.clone(), a.rodava, ctx.servicos.estado(&a.servico))).collect();
            match conferir_inicio(&lidos) {
                InicioConferido::Reiniciado => (Some(EfeitoAgora::Reiniciado), None),
                InicioConferido::NadaAIniciar => (Some(EfeitoAgora::SemInicio), None),
                InicioConferido::NaoIniciou(nomes) => {
                    (Some(EfeitoAgora::NaoReiniciado), Some(format!("O início automático foi restaurado, mas não iniciou agora: {}. Ele inicia no próximo reinício do Windows.", nomes.join(", "))))
                }
            }
        } else {
            (None, None)
        };
        resultados.push(ResultadoItem { item: *item, estado, efeito, vale_apos_reiniciar: false, motivo: motivo_item });
    }
    let estado_juntar = if tem_juntar {
        let confirmou = split.iter().all(|a| existe_servico(ctx, &a.servico) == Ok(false) || ler_split(ctx, &a.servico).is_ok_and(|v| v == a.valor));
        if confirmou {
            marcar_todos(ctx, &ids_juntar, EstadoRegistro::Desfeito)?;
        }
        Some(if confirmou { EstadoAcao::Desfeito } else { EstadoAcao::Falhou })
    } else {
        None
    };
    let ok = resultados.iter().all(|r| r.estado == EstadoAcao::Desfeito) && estado_juntar.is_none_or(|j| j == EstadoAcao::Desfeito);
    let motivo = (!ok).then(|| mensagem_falha(erro, "O Windows não confirmou a restauração. Tente o Desfazer de novo."));
    Ok(resultado(Acao::Desfazer, resultados, estado_juntar, motivo))
}

#[cfg(test)]
mod tests {
    use super::super::elevacao::teste::{Comportamento, ElevadorFalso};
    use super::super::servicos::EstadoServico;
    use super::super::servicos::teste::ServicosFalsos;
    use super::*;
    use crate::otimizacoes::ajustes::teste::db;
    use crate::otimizacoes::avancado::itens::teste::RegistroFalso;
    use std::sync::Arc;

    struct Cen {
        reg: Arc<RegistroFalso>,
        sv: Arc<ServicosFalsos>,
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
            // Serviços com `Start` automático (2) rodam; os manuais (3) estão parados (PREMISSA de teste)
            let sv = Arc::new(ServicosFalsos::default());
            for (nome, e) in [
                ("Fax", EstadoServico::Parado),
                ("DiagTrack", EstadoServico::Rodando),
                ("WSearch", EstadoServico::Rodando),
                ("Spooler", EstadoServico::Rodando),
                ("bthserv", EstadoServico::Parado),
                ("XblAuthManager", EstadoServico::Parado),
                ("XblGameSave", EstadoServico::Parado),
                ("XboxNetApiSvc", EstadoServico::Parado),
            ] {
                sv.definir(nome, e);
            }
            Cen { el: ElevadorFalso::novo(reg.clone(), sv.clone(), c), reg, sv, db: db(), planos: Mutex::new(HashMap::new()), fase: Mutex::new(Fase::Ocioso), so: So::Windows, agora: 1_000, boot: 500 }
        }
        fn ctx(&self) -> Contexto<'_> {
            Contexto { reg: &*self.reg, elevador: &self.el, servicos: &*self.sv, db: &self.db, planos: &self.planos, fase: &self.fase, so: self.so, agora: self.agora, boot_atual: self.boot }
        }
        fn start(&self, nome: &str) -> Option<u32> {
            self.reg.valor(&caminho_servico(nome), "Start")
        }
        fn delayed(&self, nome: &str) -> Option<u32> {
            self.reg.valor(&caminho_servico(nome), "DelayedAutoStart")
        }
        fn split(&self, nome: &str) -> Option<u32> {
            self.reg.valor(&caminho_servico(nome), SPLIT_NOME)
        }
        fn pedidos(&self) -> usize {
            self.el.pedidos.lock().unwrap().len()
        }
        fn aplicar(&self, itens: &[ItemMinimo]) -> Result<ResultadoAcao, String> {
            self.aplicar_juntando(itens, false)
        }
        fn aplicar_juntando(&self, itens: &[ItemMinimo], juntar: bool) -> Result<ResultadoAcao, String> {
            let p = planejar_aplicar(&self.ctx(), itens, juntar)?;
            confirmar_plano(&self.ctx(), &p.id)?;
            executar(&self.ctx(), &p.id)
        }
        fn desfazer(&self) -> Result<ResultadoAcao, String> {
            let p = planejar_desfazer(&self.ctx())?;
            confirmar_plano(&self.ctx(), &p.id)?;
            executar(&self.ctx(), &p.id)
        }
        fn estado_registro(&self, item: ItemMinimo) -> Option<EstadoRegistro> {
            self.estado_registro_de(item.texto())
        }
        fn estado_registro_de(&self, alvo: &str) -> Option<EstadoRegistro> {
            registro::ultimo_desfazivel_de(&travar(&self.db), TipoRegistro::ModoMinimo, alvo).unwrap().map(|r| r.estado)
        }
    }

    use ItemMinimo::*;

    #[test]
    fn listar_mostra_o_start_atual_e_o_estado_de_cada_item() {
        let c = Cen::novo(Comportamento::Aprovado);
        let l = listar(&c.ctx());
        assert!(l.disponivel && l.motivo.is_none() && !l.ha_item_aplicado);
        assert_eq!(l.itens.len(), 14);
        let fax = &l.itens[0];
        assert_eq!((fax.item, fax.estado, fax.marcado_por_padrao), (Fax, EstadoItem::Ativo, true));
        assert_eq!((fax.servicos[0].nome, fax.servicos[0].start), ("Fax", Some(3)));
        let busca = l.itens.iter().find(|i| i.item == Busca).unwrap();
        assert!(!busca.marcado_por_padrao);
        // Serviço que não existe nesta edição
        let retail = l.itens.iter().find(|i| i.item == RetailDemo).unwrap();
        assert_eq!((retail.estado, retail.servicos[0].start), (EstadoItem::Indisponivel, None));
    }

    #[test]
    fn listar_traz_os_itens_do_atlas_desmarcados_e_o_juntar_desmarcado() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("SysMain"), "Start", 2);
        c.reg.definir(&caminho_servico("Spooler"), SPLIT_NOME, 1);
        let l = listar(&c.ctx());
        for i in itens::ALCANCE_ATLAS {
            let v = l.itens.iter().find(|x| x.item == i).unwrap();
            assert!(!v.marcado_por_padrao && v.grupo == Grupo::DependeDoUso, "{i:?}");
        }
        assert_eq!(l.itens.iter().find(|x| x.item == PreCarregamento).unwrap().estado, EstadoItem::Ativo);
        let j = l.juntar.unwrap();
        assert_eq!(j.id, "svchost_juntar");
        assert!(!j.marcado_por_padrao && !j.desfazivel && !j.perde.is_empty());
        assert_eq!(j.servicos_juntos, vec!["Spooler"]);
        let mut c2 = Cen::novo(Comportamento::Aprovado);
        c2.so = So::MacOs;
        assert!(listar(&c2.ctx()).juntar.is_none());
    }

    #[test]
    fn fora_do_windows_a_leitura_devolve_indisponivel_sem_erro_e_sem_ler_nada() {
        let mut c = Cen::novo(Comportamento::Aprovado);
        c.so = So::MacOs;
        let l = listar(&c.ctx());
        assert!(!l.disponivel && l.motivo.is_some() && l.itens.is_empty());
        assert!(planejar_aplicar(&c.ctx(), &[Fax], false).is_err());
        assert!(planejar_aplicar(&c.ctx(), &[], true).is_err());
        assert!(planejar_desfazer(&c.ctx()).is_err());
        assert_eq!(c.pedidos(), 0);
    }

    #[test]
    fn plano_lista_o_que_desliga_e_o_que_se_perde_e_nasce_nao_confirmado() {
        let c = Cen::novo(Comportamento::Aprovado);
        // Dois itens, fora de ordem e repetido; RetailDemo não existe e entra sem erro
        let p = planejar_aplicar(&c.ctx(), &[Xbox, Fax, RetailDemo, Fax], false).unwrap();
        assert!(!p.confirmado && !p.vale_apos_reiniciar && p.acao == Acao::Aplicar);
        assert!(p.itens.iter().all(|i| i.mexe_agora.is_empty()), "Fax e Xbox estão parados: nada a parar");
        assert_eq!(p.itens.iter().map(|i| i.item).collect::<Vec<_>>(), vec![Fax, Xbox]);
        assert!(p.itens.iter().all(|i| i.perde.is_some_and(|t| !t.is_empty())));
        // Só os serviços que existem e vão mudar
        assert_eq!(p.itens[1].servicos, vec!["XblAuthManager", "XblGameSave", "XboxNetApiSvc"]);
        assert!(p.juntar.is_none(), "o juntar vem desmarcado");
        assert_eq!(p.id.len(), 32);
        assert_eq!(c.start("Fax"), Some(3), "planejar não muda nada");
        assert_eq!(c.pedidos(), 0);
    }

    #[test]
    fn plano_vazio_ou_sem_o_que_desligar_e_recusado() {
        let c = Cen::novo(Comportamento::Aprovado);
        assert!(planejar_aplicar(&c.ctx(), &[], false).is_err());
        assert!(planejar_aplicar(&c.ctx(), &[RetailDemo], false).unwrap_err().contains("Nada a desligar"));
        c.aplicar(&[Fax]).unwrap();
        assert!(planejar_aplicar(&c.ctx(), &[Fax], false).unwrap_err().contains("Nada a desligar"));
    }

    #[test]
    fn plano_recusa_valor_atual_que_o_app_nao_saberia_restaurar() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("Fax"), "Start", 7);
        assert!(planejar_aplicar(&c.ctx(), &[Fax], false).is_err());
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("Spooler"), SPLIT_NOME, 5);
        assert!(planejar_aplicar(&c.ctx(), &[Fax], true).is_err(), "valor do SvcHostSplitDisable fora do esperado");
    }

    #[test]
    fn sem_confirmar_nao_chama_o_uac_nem_gasta_o_plano() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax], false).unwrap();
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("Confirme"));
        assert_eq!((c.pedidos(), c.start("Fax")), (0, Some(3)));
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        assert_eq!(executar(&c.ctx(), &p.id).unwrap().estado, EstadoAcao::Aplicado);
    }

    #[test]
    fn plano_e_de_uso_unico_expira_e_id_desconhecido_e_recusado() {
        let mut c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax], false).unwrap();
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        executar(&c.ctx(), &p.id).unwrap();
        assert!(executar(&c.ctx(), &p.id).is_err(), "o plano foi gasto");
        assert!(executar(&c.ctx(), "00000000000000000000000000000000").is_err());
        assert!(confirmar_plano(&c.ctx(), "fax").is_err());
        let p = planejar_aplicar(&c.ctx(), &[DiagTrack], false).unwrap();
        c.agora += VALIDADE_PLANO_SEGUNDOS + 1;
        assert!(confirmar_plano(&c.ctx(), &p.id).unwrap_err().contains("expirou"));
        assert_eq!(c.start("DiagTrack"), Some(2));
    }

    #[test]
    fn aplicar_muda_so_o_start_e_so_diz_aplicado_depois_de_reler() {
        let c = Cen::novo(Comportamento::Aprovado);
        let r = c.aplicar(&[Fax, Busca]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Aplicado);
        // Fax já estava parado; a busca rodava e foi parada: nenhum item espera reinício
        assert!(!r.vale_apos_reiniciar && r.motivo.is_none() && r.juntar.is_none());
        assert_eq!(r.itens.iter().map(|i| i.efeito).collect::<Vec<_>>(), vec![Some(EfeitoAgora::JaParado), Some(EfeitoAgora::ParadoAgora)]);
        assert_eq!(c.sv.chamadas(), vec!["parar WSearch"]);
        assert_eq!((c.start("Fax"), c.start("WSearch")), (Some(4), Some(4)));
        assert_eq!(c.delayed("WSearch"), Some(1), "o Aplicar não mexe no DelayedAutoStart");
        assert_eq!(c.start("DiagTrack"), Some(2), "o que não foi pedido não muda");
        assert_eq!(c.split("DiagTrack"), None, "sem marcar o juntar, nenhum SvcHostSplitDisable");
        assert_eq!(c.estado_registro(Fax), Some(EstadoRegistro::Aplicado));
        let l = listar(&c.ctx());
        assert!(l.ha_item_aplicado && !l.reinicio_pendente, "tudo parou na hora: nada vale só após reiniciar");
        assert_eq!(l.itens.iter().find(|i| i.item == Busca).unwrap().estado, EstadoItem::Desligado);
    }

    #[test]
    fn servico_que_nao_para_fica_desligado_e_vale_apos_reiniciar_so_naquele_item() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.sv.nao_para.lock().unwrap().insert("WSearch".into());
        let r = c.aplicar(&[Fax, Busca, DiagTrack]).unwrap();
        // O `Start` fica gravado: o item conta como aplicado, e a falha de parada é só do item
        assert_eq!(r.estado, EstadoAcao::Aplicado);
        assert!(r.vale_apos_reiniciar && r.motivo.is_none());
        let por_item = |i: ItemMinimo| r.itens.iter().find(|x| x.item == i).unwrap();
        assert_eq!((por_item(Busca).efeito, por_item(Busca).vale_apos_reiniciar), (Some(EfeitoAgora::ValeAposReiniciar), true));
        assert!(por_item(Busca).motivo.as_deref().unwrap().contains("WSearch"));
        assert_eq!((por_item(DiagTrack).efeito, por_item(DiagTrack).vale_apos_reiniciar), (Some(EfeitoAgora::ParadoAgora), false));
        assert_eq!(por_item(Fax).efeito, Some(EfeitoAgora::JaParado));
        assert_eq!((c.start("WSearch"), c.sv.estado_de("WSearch")), (Some(4), Some(EstadoServico::Rodando)), "falha de parada não desfaz o Start");
        assert_eq!(c.estado_registro(Busca), Some(EstadoRegistro::Aplicado));
        // "Vale após reiniciar" é por item, e some depois que o Windows reinicia
        let l = listar(&c.ctx());
        let rp = |i: ItemMinimo| l.itens.iter().find(|x| x.item == i).unwrap().reinicio_pendente;
        assert!(l.reinicio_pendente && rp(Busca) && !rp(DiagTrack) && !rp(Fax));
        let mut c2 = c;
        c2.boot += TOLERANCIA_BOOT_SEGUNDOS + 100;
        assert!(!listar(&c2.ctx()).reinicio_pendente);
    }

    #[test]
    fn so_diz_parado_agora_se_a_releitura_confirma() {
        // O processo elevado "deu certo", mas o serviço segue rodando (sc.exe não derrubou)
        let c = Cen::novo(Comportamento::NaoConfirma);
        let r = c.aplicar(&[Busca]).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou, "o Start nem mudou");
        assert!(r.itens[0].efeito.is_none() && !r.itens[0].vale_apos_reiniciar);
        // Start gravado, mas o serviço fica em transição (nem RUNNING nem STOPPED): não é "parado"
        let c = Cen::novo(Comportamento::Aprovado);
        c.sv.nao_para.lock().unwrap().insert("DiagTrack".into());
        c.sv.definir("DiagTrack", EstadoServico::Intermediario);
        let r = c.aplicar(&[DiagTrack]).unwrap();
        assert_eq!(r.itens[0].efeito, Some(EfeitoAgora::ValeAposReiniciar));
    }

    #[test]
    fn plano_mostra_o_que_sera_parado_agora() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[Fax, DiagTrack], false).unwrap();
        assert!(p.itens[0].mexe_agora.is_empty());
        assert_eq!(p.itens[1].mexe_agora, vec!["DiagTrack"]);
        assert_eq!(c.sv.chamadas(), Vec::<String>::new(), "planejar não para nada");
    }

    #[test]
    fn desfazer_inicia_so_o_servico_que_rodava_antes_de_aplicar() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Fax, DiagTrack]).unwrap();
        assert_eq!(c.sv.estado_de("DiagTrack"), Some(EstadoServico::Parado));
        let p = planejar_desfazer(&c.ctx()).unwrap();
        assert_eq!(p.itens.iter().find(|i| i.item == DiagTrack).unwrap().mexe_agora, vec!["DiagTrack"]);
        assert!(p.itens.iter().find(|i| i.item == Fax).unwrap().mexe_agora.is_empty());
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Desfeito);
        assert_eq!((c.start("DiagTrack"), c.start("Fax")), (Some(2), Some(3)));
        assert_eq!(c.sv.estado_de("DiagTrack"), Some(EstadoServico::Rodando));
        assert_eq!(c.sv.estado_de("Fax"), Some(EstadoServico::Parado), "o Fax não rodava: continua parado");
        assert_eq!(c.sv.chamadas(), vec!["parar DiagTrack", "iniciar DiagTrack"]);
        let por_item = |i: ItemMinimo| r.itens.iter().find(|x| x.item == i).unwrap().efeito;
        assert_eq!((por_item(DiagTrack), por_item(Fax)), (Some(EfeitoAgora::Reiniciado), Some(EfeitoAgora::SemInicio)));
    }

    #[test]
    fn falha_ao_iniciar_no_desfazer_mantem_o_start_restaurado_e_relata() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[DiagTrack]).unwrap();
        c.sv.nao_inicia.lock().unwrap().insert("DiagTrack".into());
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Desfeito, "a restauração do Start vale");
        assert_eq!(c.start("DiagTrack"), Some(2));
        assert_eq!(r.itens[0].efeito, Some(EfeitoAgora::NaoReiniciado));
        assert!(r.itens[0].motivo.as_deref().unwrap().contains("DiagTrack"));
        assert!(planejar_desfazer(&c.ctx()).is_err(), "o registro foi dado como desfeito");
    }

    #[test]
    fn registro_antigo_sem_o_campo_rodava_nao_inicia_nada() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[DiagTrack]).unwrap();
        // Regrava o valor anterior como era antes de D-085 (JSON sem `rodava`)
        let reg = registro::ultimo_desfazivel_de(&travar(&c.db), TipoRegistro::ModoMinimo, "diag_track").unwrap().unwrap();
        assert!(reg.anterior.contains("rodava"));
        travar(&c.db).conexao().execute("UPDATE otimizacoes_registro SET anterior = ?1 WHERE id = ?2", rusqlite::params![r#"[{"servico":"DiagTrack","start":2,"delayed":null}]"#, reg.id]).unwrap();
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Desfeito);
        assert_eq!(c.start("DiagTrack"), Some(2));
        assert_eq!(c.sv.estado_de("DiagTrack"), Some(EstadoServico::Parado), "sem o campo, não se sabe que rodava: não inicia");
        assert_eq!(r.itens[0].efeito, Some(EfeitoAgora::SemInicio));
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
        let p = planejar_aplicar(&c.ctx(), &[Fax], false).unwrap();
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
        let p = planejar_aplicar(&c.ctx(), &[Fax], true).unwrap();
        let json = serde_json::to_string(&p).unwrap();
        for proibido in ["SYSTEM", "CurrentControlSet", "HKLM", "caminho"] {
            assert!(!json.contains(proibido), "{proibido}: {json}");
        }
    }

    // ---- SvcHostSplitDisable (RN24d.6, D-082) ----

    #[test]
    fn plano_do_juntar_lista_so_os_servicos_ligados_que_nao_vao_ser_desligados() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("PrintWorkFlowUserSvc"), "Start", 4);
        let p = planejar_aplicar(&c.ctx(), &[Fax, Xbox], true).unwrap();
        assert_eq!(p.itens.iter().map(|i| i.item).collect::<Vec<_>>(), vec![Fax, Xbox]);
        let j = p.juntar.unwrap();
        assert!(j.perde.is_some_and(|t| !t.is_empty()));
        // Na ordem da lista; Fax e Xbox (desligados no mesmo plano) e o desativado ficam fora
        assert_eq!(j.servicos, vec!["DiagTrack", "Spooler", "WSearch", "bthserv"]);
        assert!(j.servicos.iter().all(|s| itens::item_do_servico(s).is_some()), "só serviços da lista fechada");
        assert_eq!((c.split("Spooler"), c.pedidos()), (None, 0), "planejar não muda nada");
    }

    #[test]
    fn juntar_pode_ir_sozinho_e_sem_nada_a_juntar_e_recusado() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[], true).unwrap();
        assert!(p.itens.is_empty() && p.juntar.is_some());
        let vazio = Cen::novo(Comportamento::Aprovado);
        for nome in ["Fax", "DiagTrack", "WSearch", "Spooler", "bthserv", "XblAuthManager", "XblGameSave", "XboxNetApiSvc"] {
            vazio.reg.definir(&caminho_servico(nome), SPLIT_NOME, 1);
        }
        assert!(planejar_aplicar(&vazio.ctx(), &[], true).unwrap_err().contains("Nada a fazer"));
    }

    #[test]
    fn juntar_aplica_e_so_diz_aplicado_depois_de_reler() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("Spooler"), SPLIT_NOME, 0);
        let r = c.aplicar_juntando(&[Fax], true).unwrap();
        assert_eq!((r.estado, r.juntar), (EstadoAcao::Aplicado, Some(EstadoAcao::Aplicado)));
        assert!(r.vale_apos_reiniciar && r.motivo.is_none());
        for nome in ["DiagTrack", "Spooler", "WSearch", "bthserv", "XblGameSave"] {
            assert_eq!(c.split(nome), Some(1), "{nome}");
        }
        assert_eq!((c.start("Fax"), c.split("Fax")), (Some(4), None));
        assert_eq!(c.start("Spooler"), Some(2), "juntar não mexe no Start");
        assert_eq!(c.estado_registro_de(ID_JUNTAR), Some(EstadoRegistro::Aplicado));
        let l = listar(&c.ctx());
        let j = l.juntar.unwrap();
        assert!(j.desfazivel && j.reinicio_pendente && l.ha_item_aplicado);
        // Um lote só, com o Fax e o juntar
        assert_eq!(registro::historico(&travar(&c.db), c.agora).unwrap()[0].itens.len(), 2);
    }

    #[test]
    fn juntar_que_nao_confirma_nao_diz_aplicado_e_nao_oferece_desfazer() {
        let c = Cen::novo(Comportamento::NaoConfirma);
        let r = c.aplicar_juntando(&[], true).unwrap();
        assert_eq!((r.estado, r.juntar), (EstadoAcao::Falhou, Some(EstadoAcao::Falhou)));
        assert!(!r.vale_apos_reiniciar && r.motivo.is_some());
        assert_eq!(c.estado_registro_de(ID_JUNTAR), None);
    }

    #[test]
    fn juntar_com_uac_negado_nao_muda_nada() {
        let c = Cen::novo(Comportamento::Negado);
        let escritas = *c.reg.escritas.lock().unwrap();
        let r = c.aplicar_juntando(&[Fax], true).unwrap();
        assert_eq!((r.estado, r.juntar), (EstadoAcao::Negado, Some(EstadoAcao::Negado)));
        assert_eq!((c.split("Spooler"), c.start("Fax"), *c.reg.escritas.lock().unwrap()), (None, Some(3), escritas));
        assert_eq!((c.estado_registro_de(ID_JUNTAR), c.estado_registro(Fax)), (None, None));
    }

    #[test]
    fn desfazer_do_juntar_restaura_o_valor_anterior_ou_apaga() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.reg.definir(&caminho_servico("Spooler"), SPLIT_NOME, 0);
        c.aplicar_juntando(&[], true).unwrap();
        assert_eq!((c.split("Spooler"), c.split("WSearch")), (Some(1), Some(1)));
        let p = planejar_desfazer(&c.ctx()).unwrap();
        assert!(p.itens.is_empty() && p.juntar.as_ref().is_some_and(|j| j.servicos.contains(&"Spooler".to_string())));
        let r = c.desfazer().unwrap();
        assert_eq!((r.estado, r.juntar), (EstadoAcao::Desfeito, Some(EstadoAcao::Desfeito)));
        assert_eq!(c.split("Spooler"), Some(0), "tinha 0: volta a 0");
        assert_eq!(c.split("WSearch"), None, "não existia: é apagado");
        assert_eq!(c.estado_registro_de(ID_JUNTAR), None);
        assert!(planejar_desfazer(&c.ctx()).is_err());
    }

    #[test]
    fn desfazer_restaura_start_e_juntar_num_so_uac_mesmo_no_mesmo_servico() {
        // Juntou o Spooler e, depois, desligou a Impressão: o Desfazer devolve os dois valores
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar_juntando(&[], true).unwrap();
        c.aplicar(&[Impressao]).unwrap();
        let antes = c.pedidos();
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Desfeito);
        assert_eq!(c.pedidos(), antes + 1, "um só UAC");
        assert_eq!((c.start("Spooler"), c.split("Spooler")), (Some(2), None));
    }

    #[test]
    fn desfazer_do_juntar_com_uac_negado_nao_muda_nada_e_segue_desfazivel() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar_juntando(&[], true).unwrap();
        *c.el.comportamento.lock().unwrap() = Comportamento::Negado;
        let r = c.desfazer().unwrap();
        assert_eq!((r.estado, r.juntar), (EstadoAcao::Negado, Some(EstadoAcao::Negado)));
        assert_eq!(c.split("Spooler"), Some(1));
        assert_eq!(c.estado_registro_de(ID_JUNTAR), Some(EstadoRegistro::Aplicado));
    }

    #[test]
    fn desfazer_do_juntar_recusa_servico_fora_da_lista_ou_valor_invalido() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar_juntando(&[], true).unwrap();
        for json in [r#"[{"servico":"RpcSs","valor":null}]"#, r#"[{"servico":"Spooler","valor":7}]"#, "lixo"] {
            registro::gravar(&travar(&c.db), 2_000, None, TipoRegistro::ModoMinimo, ID_JUNTAR, json).unwrap();
            let escritas = *c.reg.escritas.lock().unwrap();
            assert!(c.desfazer().is_err(), "{json}");
            assert_eq!((c.split("Spooler"), *c.reg.escritas.lock().unwrap()), (Some(1), escritas));
            let r = registro::ultimo_desfazivel_de(&travar(&c.db), TipoRegistro::ModoMinimo, ID_JUNTAR).unwrap().unwrap();
            registro::marcar(&travar(&c.db), r.id, EstadoRegistro::Falhou).unwrap();
        }
    }

    // ---- Correções do revisor ----

    #[test]
    fn falha_ao_gravar_no_meio_marca_os_ja_gravados_como_falhou() {
        // (a) A segunda gravação falha: o registro do Fax, já gravado, não pode ficar `pendente`
        let c = Cen::novo(Comportamento::Aprovado);
        travar(&c.db)
            .conexao()
            .execute_batch(
                "CREATE TRIGGER falha_simulada BEFORE INSERT ON otimizacoes_registro WHEN NEW.alvo = 'diag_track'
                 BEGIN SELECT RAISE(ABORT, 'falha simulada'); END;",
            )
            .unwrap();
        assert!(c.aplicar(&[Fax, DiagTrack]).unwrap_err().contains("falha simulada"));
        assert_eq!((c.estado_registro(Fax), c.pedidos()), (None, 0), "nada desfazível e nenhum UAC");
        assert!(!listar(&c.ctx()).ha_item_aplicado);
    }

    #[test]
    fn pedido_recusado_antes_do_uac_marca_os_registros_como_falhou() {
        // (a) PedidoMinimo::aplicar_juntando recusa (aqui, id de plano fora do formato)
        let c = Cen::novo(Comportamento::Aprovado);
        let id = "plano-invalido";
        travar_mapa(&c.planos).insert(id.into(), Plano { id: id.into(), acao: Acao::Aplicar, itens: vec![Fax], juntar: true, servicos_juntar: conferir_aplicar(&c.ctx(), &[Fax], true).unwrap().nomes_juntar(), criado_em: c.agora, confirmado: true });
        assert!(executar(&c.ctx(), id).unwrap_err().contains("Identificador"));
        assert_eq!((c.estado_registro(Fax), c.estado_registro_de(ID_JUNTAR), c.pedidos()), (None, None, 0));
    }

    #[test]
    fn desfazer_pula_servico_que_sumiu_e_restaura_os_outros() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar_juntando(&[Xbox], true).unwrap();
        // Uma atualização do Windows removeu dois serviços guardados
        c.reg.valores.lock().unwrap().retain(|(caminho, _), _| *caminho != caminho_servico("XblGameSave"));
        c.reg.valores.lock().unwrap().retain(|(caminho, _), _| *caminho != caminho_servico("Spooler"));
        let r = c.desfazer().unwrap();
        assert_eq!((r.estado, r.juntar), (EstadoAcao::Desfeito, Some(EstadoAcao::Desfeito)), "{:?}", r.motivo);
        assert_eq!((c.start("XblAuthManager"), c.start("XboxNetApiSvc")), (Some(3), Some(3)));
        assert_eq!(c.split("WSearch"), None, "o juntar dos que existem foi restaurado");
        assert!(planejar_desfazer(&c.ctx()).is_err(), "nada mais desfazível");
    }

    #[test]
    fn execucao_recusa_se_os_servicos_a_juntar_mudaram_desde_a_confirmacao() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar_aplicar(&c.ctx(), &[], true).unwrap();
        assert!(p.juntar.as_ref().unwrap().servicos.contains(&"Spooler".to_string()));
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        // Depois da confirmação, o Spooler foi desativado: a lista de agora não é a que o usuário viu
        c.reg.definir(&caminho_servico("Spooler"), "Start", 4);
        let antes = c.pedidos();
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("mudaram desde a confirmação"));
        assert_eq!((c.pedidos(), c.split("WSearch"), c.estado_registro_de(ID_JUNTAR)), (antes, None, None));
    }

    #[test]
    fn desfazer_considera_todos_os_registros_desfaziveis_do_item() {
        // (b) Xbox aplicado em duas vezes: um Desfazer só restaura os quatro serviços
        let c = Cen::novo(Comportamento::Aprovado);
        c.aplicar(&[Xbox]).unwrap();
        // Alguém religou um serviço (agora automático); o Modo mínimo desliga de novo
        c.reg.definir(&caminho_servico("XblGameSave"), "Start", 2);
        assert_eq!(listar(&c.ctx()).itens.iter().find(|i| i.item == Xbox).unwrap().estado, EstadoItem::Parcial);
        c.aplicar(&[Xbox]).unwrap();
        assert_eq!(registro::desfaziveis_de(&travar(&c.db), TipoRegistro::ModoMinimo, "xbox").unwrap().len(), 2);
        let p = planejar_desfazer(&c.ctx()).unwrap();
        assert_eq!(p.itens[0].servicos, vec!["XblGameSave", "XblAuthManager", "XboxNetApiSvc"]);
        let r = c.desfazer().unwrap();
        assert_eq!(r.estado, EstadoAcao::Desfeito);
        // O mais novo vale para o serviço que está nos dois (o valor de antes da última mudança)
        assert_eq!((c.start("XblAuthManager"), c.start("XblGameSave"), c.start("XboxNetApiSvc")), (Some(3), Some(2), Some(3)));
        assert!(registro::desfaziveis_de(&travar(&c.db), TipoRegistro::ModoMinimo, "xbox").unwrap().is_empty(), "os dois registros viram desfeito");
        assert!(planejar_desfazer(&c.ctx()).is_err());
    }
}
