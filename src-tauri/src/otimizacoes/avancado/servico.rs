//! Fluxo do Avançado (RN24b): listar o estado, gerar um plano no backend (id opaco), confirmar o
//! risco alto, executar pela elevação e só então dizer "aplicado", depois de reler o registro.
//! A tela manda só o id do plano (D-035). A trava contra repetição fica aqui (`Fase`) e, nos
//! commands, na trava única das otimizações (D-045).

use super::elevacao::{self, Elevador, PedidoElevado, ResultadoElevacao};
use super::itens::{self, Acao, ItemAvancado, Mito, Quando, RegistroMaquina};
use crate::historico::db::Db;
use crate::otimizacoes::registro::{self, EstadoRegistro, TipoRegistro, travar};
use crate::otimizacoes::tipos::{Risco, So};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

// PREMISSA: um plano vale 10 minutos e só uma vez (a tela gera o plano ao abrir a confirmação)
pub const VALIDADE_PLANO_SEGUNDOS: i64 = 600;
// PREMISSA: o horário de boot lido do sistema varia alguns segundos entre leituras; só um boot
// mais de 2 minutos depois do registrado conta como reinício
pub const TOLERANCIA_BOOT_SEGUNDOS: i64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Fase {
    #[default]
    Ocioso,
    /// O UAC está aberto; a tela mostra a espera e trava os outros itens
    AguardandoPermissao { item: ItemAvancado },
}

#[derive(Debug, Clone)]
pub struct Plano {
    pub id: String,
    pub item: ItemAvancado,
    pub acao: Acao,
    pub criado_em: i64,
    /// Só no Desfazer: o registro do valor anterior
    pub registro_id: Option<i64>,
    /// Confirmação própria do risco alto: nasce falsa, nunca vem marcada
    pub confirmado: bool,
}

impl Plano {
    fn exige_confirmacao(&self) -> bool {
        self.acao == Acao::Aplicar && itens::definicao(self.item).exige_confirmacao()
    }
}

pub type Planos = Mutex<HashMap<String, Plano>>;

pub struct Contexto<'a> {
    pub reg: &'a dyn RegistroMaquina,
    pub elevador: &'a dyn Elevador,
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

/// Id opaco de 32 hexadecimais. Não é segredo: o que protege é o plano só existir no backend
pub fn novo_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut partes = [0u64; 2];
    for (i, p) in partes.iter_mut().enumerate() {
        // `RandomState` traz chaves aleatórias do sistema operacional
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(n);
        h.write_u64(nanos);
        h.write_u64(i as u64);
        *p = h.finish();
    }
    format!("{:016x}{:016x}", partes[0], partes[1])
}

// ---- Listar ----

#[derive(Debug, Clone, Serialize)]
pub struct ItemVisivel {
    pub item: ItemAvancado,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub risco: Risco,
    pub vale: Quando,
    pub exige_confirmacao: bool,
    pub aviso: Option<&'static str>,
    /// Estado lido agora do registro (não do histórico)
    pub aplicado: bool,
    /// Política ou BIOS: sem botão de aplicar, com o motivo escrito
    pub indisponivel: Option<String>,
    pub erro_leitura: Option<String>,
    /// Aplicado e ainda sem reiniciar o Windows ("vale após reiniciar")
    pub reinicio_pendente: bool,
    /// Registro a usar no Desfazer
    pub registro_id: Option<i64>,
    pub aplicado_em: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListaAvancado {
    pub disponivel: bool,
    pub motivo: Option<&'static str>,
    pub itens: Vec<ItemVisivel>,
    pub mitos: Vec<Mito>,
    pub fase: Fase,
}

pub fn listar(ctx: &Contexto) -> ListaAvancado {
    let fase = *travar_mapa(ctx.fase);
    if let Err(motivo) = itens::so_windows(ctx.so) {
        return ListaAvancado { disponivel: false, motivo: Some(motivo), itens: vec![], mitos: vec![], fase };
    }
    let itens = itens::DEFINICOES.iter().map(|def| item_visivel(ctx, def)).collect();
    ListaAvancado { disponivel: true, motivo: None, itens, mitos: itens::MITOS.to_vec(), fase }
}

fn item_visivel(ctx: &Contexto, def: &'static itens::Definicao) -> ItemVisivel {
    let mut erro_leitura = None;
    let aplicado = match itens::ler_item(ctx.reg, def) {
        Ok(atuais) => itens::esta_aplicado(def, &atuais),
        Err(e) => {
            erro_leitura = Some(e);
            false
        }
    };
    let indisponivel = match itens::indisponivel(ctx.reg, def) {
        Ok(m) => m,
        Err(e) => {
            erro_leitura.get_or_insert(e);
            None
        }
    };
    let registro = registro::ultimo_desfazivel_de(&travar(ctx.db), TipoRegistro::Avancado, def.item.texto())
        .ok()
        .flatten()
        // Só oferece Desfazer se o item está aplicado ou ficou pela metade (`pendente`)
        .filter(|r| aplicado || r.estado == EstadoRegistro::Pendente);
    let reinicio_pendente = def.quando == Quando::AposReiniciar
        && aplicado
        && registro.as_ref().is_some_and(|r| {
            r.estado == EstadoRegistro::Aplicado
                && registro::boot_do_registro(&travar(ctx.db), r.id).ok().flatten().is_some_and(|b| ctx.boot_atual <= b + TOLERANCIA_BOOT_SEGUNDOS)
        });
    ItemVisivel {
        item: def.item,
        titulo: def.titulo,
        descricao: def.descricao,
        risco: def.risco,
        vale: def.quando,
        exige_confirmacao: def.exige_confirmacao(),
        aviso: def.aviso(),
        aplicado,
        indisponivel,
        erro_leitura,
        reinicio_pendente,
        registro_id: registro.as_ref().map(|r| r.id),
        aplicado_em: registro.map(|r| r.criado_em),
    }
}

// ---- Plano ----

#[derive(Debug, Clone, Serialize)]
pub struct PlanoVisivel {
    /// Id opaco: é só isto que a tela devolve para confirmar e executar
    pub id: String,
    pub item: ItemAvancado,
    pub acao: Acao,
    pub titulo: &'static str,
    pub risco: Risco,
    pub vale: Quando,
    pub exige_confirmacao: bool,
    /// Nunca vem marcado: só `confirmar_plano` muda
    pub confirmado: bool,
    pub aviso: Option<&'static str>,
}

fn visivel(p: &Plano) -> PlanoVisivel {
    let def = itens::definicao(p.item);
    PlanoVisivel {
        id: p.id.clone(),
        item: p.item,
        acao: p.acao,
        titulo: def.titulo,
        risco: def.risco,
        vale: def.quando,
        exige_confirmacao: p.exige_confirmacao(),
        confirmado: p.confirmado,
        aviso: def.aviso(),
    }
}

/// Confere que o item pode ser aplicado agora e devolve os valores atuais
fn conferir_aplicar(ctx: &Contexto, item: ItemAvancado) -> Result<Vec<Option<u32>>, String> {
    let def = itens::definicao(item);
    if let Some(motivo) = itens::indisponivel(ctx.reg, def)? {
        return Err(format!("Indisponível: {motivo}"));
    }
    let atuais = itens::ler_item(ctx.reg, def).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
    if itens::esta_aplicado(def, &atuais) {
        return Err("Este item já está aplicado.".into());
    }
    // Um valor que o app não saberia restaurar pelo caminho validado: não mexe
    itens::validar_valores(def, &atuais)?;
    Ok(atuais)
}

pub fn planejar(ctx: &Contexto, item: ItemAvancado, acao: Acao) -> Result<PlanoVisivel, String> {
    itens::so_windows(ctx.so)?;
    let registro_id = match acao {
        Acao::Aplicar => {
            conferir_aplicar(ctx, item)?;
            None
        }
        Acao::Desfazer => {
            let r = registro::ultimo_desfazivel_de(&travar(ctx.db), TipoRegistro::Avancado, item.texto())
                .map_err(erro_db)?
                .ok_or("Não há o que desfazer neste item (o app guarda por 30 dias).")?;
            Some(r.id)
        }
    };
    let plano = Plano { id: novo_id(), item, acao, criado_em: ctx.agora, registro_id, confirmado: false };
    let v = visivel(&plano);
    let mut mapa = travar_mapa(ctx.planos);
    // Plano velho ou do mesmo item e ação deixa de valer: o mapa fica pequeno
    mapa.retain(|_, p| ctx.agora - p.criado_em <= VALIDADE_PLANO_SEGUNDOS && !(p.item == item && p.acao == acao));
    mapa.insert(plano.id.clone(), plano);
    Ok(v)
}

/// A confirmação própria do risco alto (a caixa com "Cancelar" como padrão)
pub fn confirmar_plano(ctx: &Contexto, id: &str) -> Result<PlanoVisivel, String> {
    let mut mapa = travar_mapa(ctx.planos);
    let plano = mapa.get_mut(id).ok_or("Esse plano não existe mais. Peça a ação de novo.")?;
    if ctx.agora - plano.criado_em > VALIDADE_PLANO_SEGUNDOS {
        mapa.remove(id);
        return Err("Esse plano expirou. Peça a ação de novo.".into());
    }
    plano.confirmado = true;
    Ok(visivel(plano))
}

// ---- Executar ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoAcao {
    Aplicado,
    Desfeito,
    /// UAC recusado: nada mudou
    Negado,
    Falhou,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoAcao {
    pub item: ItemAvancado,
    pub acao: Acao,
    pub estado: EstadoAcao,
    pub vale_apos_reiniciar: bool,
    pub motivo: Option<String>,
    pub registro_id: Option<i64>,
}

/// Marca a fase de espera e a solta ao sair de escopo; recusa se já há outra em andamento
struct EmEspera<'a>(&'a Mutex<Fase>);

impl<'a> EmEspera<'a> {
    fn comecar(fase: &'a Mutex<Fase>, item: ItemAvancado) -> Result<Self, String> {
        let mut f = travar_mapa(fase);
        if *f != Fase::Ocioso {
            return Err("Já existe uma ação do Avançado esperando permissão. Espere terminar.".into());
        }
        *f = Fase::AguardandoPermissao { item };
        Ok(EmEspera(fase))
    }
}

impl Drop for EmEspera<'_> {
    fn drop(&mut self) {
        *travar_mapa(self.0) = Fase::Ocioso;
    }
}

fn pedir_elevacao(ctx: &Contexto, pedido: &PedidoElevado) -> ResultadoElevacao {
    elevacao::apagar_resposta(&pedido.id);
    let r = ctx.elevador.executar(pedido);
    elevacao::apagar_resposta(&pedido.id);
    r
}

fn resultado(plano: &Plano, estado: EstadoAcao, motivo: Option<String>, registro_id: Option<i64>) -> ResultadoAcao {
    let vale = plano.acao == Acao::Aplicar && estado == EstadoAcao::Aplicado && itens::definicao(plano.item).quando == Quando::AposReiniciar;
    ResultadoAcao { item: plano.item, acao: plano.acao, estado, vale_apos_reiniciar: vale, motivo, registro_id }
}

pub fn executar(ctx: &Contexto, id: &str) -> Result<ResultadoAcao, String> {
    itens::so_windows(ctx.so)?;
    // Primeiro a fase: uma segunda chamada durante o UAC volta aqui, sem gastar o plano
    let plano_previo = travar_mapa(ctx.planos).get(id).map(|p| p.item).ok_or("Esse plano não existe mais. Peça a ação de novo.")?;
    let _espera = EmEspera::comecar(ctx.fase, plano_previo)?;
    let plano = {
        let mut mapa = travar_mapa(ctx.planos);
        let p = mapa.get(id).cloned().ok_or("Esse plano não existe mais. Peça a ação de novo.")?;
        if ctx.agora - p.criado_em > VALIDADE_PLANO_SEGUNDOS {
            mapa.remove(id);
            return Err("Esse plano expirou. Peça a ação de novo.".into());
        }
        if p.exige_confirmacao() && !p.confirmado {
            return Err("Este item reduz a segurança do Windows e precisa da sua confirmação.".into());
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

fn executar_aplicar(ctx: &Contexto, plano: &Plano) -> Result<ResultadoAcao, String> {
    let def = itens::definicao(plano.item);
    let atuais = conferir_aplicar(ctx, plano.item)?;
    let json = serde_json::to_string(&atuais).map_err(|e| e.to_string())?;
    // O valor anterior (inclusive "a chave não existia") fica gravado ANTES de pedir o administrador (RN20)
    let rid = registro::gravar(&travar(ctx.db), ctx.agora, None, TipoRegistro::Avancado, plano.item.texto(), &json).map_err(erro_db)?;
    let pedido = PedidoElevado::aplicar(plano.item, &plano.id)?;
    let erro = match pedir_elevacao(ctx, &pedido) {
        ResultadoElevacao::Negado => {
            let _ = registro::marcar(&travar(ctx.db), rid, EstadoRegistro::Falhou);
            return Ok(resultado(plano, EstadoAcao::Negado, Some("Permissão negada. Nada foi alterado.".into()), None));
        }
        ResultadoElevacao::Executado { erro } => erro,
        ResultadoElevacao::NaoIniciou(m) => Some(m),
    };
    // Só "aplicado" se a leitura confirmar (RN24b.3)
    match itens::ler_item(ctx.reg, def) {
        Ok(depois) if itens::esta_aplicado(def, &depois) => {
            registro::marcar(&travar(ctx.db), rid, EstadoRegistro::Aplicado).map_err(erro_db)?;
            if def.quando == Quando::AposReiniciar {
                registro::gravar_boot(&travar(ctx.db), rid, ctx.boot_atual).map_err(erro_db)?;
            }
            Ok(resultado(plano, EstadoAcao::Aplicado, None, Some(rid)))
        }
        Ok(depois) if depois == atuais => {
            let _ = registro::marcar(&travar(ctx.db), rid, EstadoRegistro::Falhou);
            let motivo = match erro {
                Some(e) => format!("{e}. Nada foi alterado."),
                None => "O Windows não confirmou a alteração. Nada foi alterado.".to_string(),
            };
            Ok(resultado(plano, EstadoAcao::Falhou, Some(motivo), None))
        }
        // Ficou no meio do caminho: o registro continua `pendente`, com Desfazer
        Ok(_) => Ok(resultado(plano, EstadoAcao::Falhou, Some("O item ficou alterado em parte. Use o Desfazer para restaurar.".into()), Some(rid))),
        Err(e) => Ok(resultado(
            plano,
            EstadoAcao::Falhou,
            Some(format!("Não foi possível conferir o resultado: {e}. Se o item mudou, use o Desfazer.")),
            Some(rid),
        )),
    }
}

fn executar_desfazer(ctx: &Contexto, plano: &Plano) -> Result<ResultadoAcao, String> {
    let def = itens::definicao(plano.item);
    let rid = plano.registro_id.ok_or("Plano de desfazer sem registro.")?;
    let r = registro::buscar(&travar(ctx.db), rid)
        .map_err(erro_db)?
        .ok_or("Esse registro não existe mais (o app guarda por 30 dias).")?;
    if r.tipo != TipoRegistro::Avancado || r.alvo != plano.item.texto() || !r.estado.desfazivel() {
        return Err("Não há o que desfazer neste item.".into());
    }
    let anteriores: Vec<Option<u32>> =
        serde_json::from_str(&r.anterior).map_err(|_| "O valor anterior guardado está ilegível.".to_string())?;
    itens::validar_valores(def, &anteriores)?;
    let antes = itens::ler_item(ctx.reg, def).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
    let pedido = PedidoElevado::desfazer(plano.item, anteriores.clone(), &plano.id)?;
    let erro = match pedir_elevacao(ctx, &pedido) {
        ResultadoElevacao::Negado => {
            return Ok(resultado(plano, EstadoAcao::Negado, Some("Permissão negada. Nada foi alterado.".into()), Some(rid)));
        }
        ResultadoElevacao::Executado { erro } => erro,
        ResultadoElevacao::NaoIniciou(m) => Some(m),
    };
    match itens::ler_item(ctx.reg, def) {
        Ok(depois) if depois == anteriores => {
            registro::marcar(&travar(ctx.db), rid, EstadoRegistro::Desfeito).map_err(erro_db)?;
            Ok(resultado(plano, EstadoAcao::Desfeito, None, Some(rid)))
        }
        Ok(depois) if depois == antes => Ok(resultado(
            plano,
            EstadoAcao::Falhou,
            Some(erro.unwrap_or_else(|| "O Windows não confirmou a restauração. Nada foi alterado.".into())),
            Some(rid),
        )),
        Ok(_) => Ok(resultado(plano, EstadoAcao::Falhou, Some("O item ficou restaurado em parte. Tente o Desfazer de novo.".into()), Some(rid))),
        Err(e) => Ok(resultado(plano, EstadoAcao::Falhou, Some(format!("Não foi possível conferir o resultado: {e}.")), Some(rid))),
    }
}

#[cfg(test)]
mod tests {
    use super::super::elevacao::teste::{Comportamento, ElevadorFalso};
    use super::super::itens::teste::RegistroFalso;
    use super::*;
    use crate::otimizacoes::ajustes::teste::{SistemaFalso, db};
    use crate::otimizacoes::desfazer::{self, Contexto as CtxDesfazer};
    use crate::otimizacoes::inicializacao::teste::InicializacaoFalsa;
    use std::sync::Arc;

    struct Cen {
        reg: Arc<RegistroFalso>,
        el: ElevadorFalso,
        db: Mutex<Db>,
        planos: Planos,
        fase: Arc<Mutex<Fase>>,
        so: So,
        agora: i64,
        boot: i64,
    }

    impl Cen {
        fn novo(c: Comportamento) -> Self {
            let reg = Arc::new(RegistroFalso::default());
            Cen {
                el: ElevadorFalso::novo(reg.clone(), c),
                reg,
                db: db(),
                planos: Mutex::new(HashMap::new()),
                fase: Arc::new(Mutex::new(Fase::Ocioso)),
                so: So::Windows,
                agora: 1_000,
                boot: 500,
            }
        }
        fn ctx(&self) -> Contexto<'_> {
            Contexto { reg: &*self.reg, elevador: &self.el, db: &self.db, planos: &self.planos, fase: &self.fase, so: self.so, agora: self.agora, boot_atual: self.boot }
        }
        fn valor(&self, i: ItemAvancado, n: usize) -> Option<u32> {
            let e = itens::definicao(i).entradas[n];
            self.reg.valor(e.caminho, e.nome)
        }
        fn estado_do_registro(&self, id: i64) -> EstadoRegistro {
            registro::buscar(&travar(&self.db), id).unwrap().unwrap().estado
        }
        /// Plano, confirmação (se pedida) e execução, como a tela faz
        fn rodar(&self, i: ItemAvancado, a: Acao) -> Result<ResultadoAcao, String> {
            let p = planejar(&self.ctx(), i, a)?;
            if p.exige_confirmacao {
                confirmar_plano(&self.ctx(), &p.id)?;
            }
            executar(&self.ctx(), &p.id)
        }
        fn pedidos(&self) -> usize {
            self.el.pedidos.lock().unwrap().len()
        }
    }

    use ItemAvancado::*;

    #[test]
    fn plano_tem_id_opaco_unico_e_nada_de_chave_ou_valor_para_a_tela() {
        let c = Cen::novo(Comportamento::Aprovado);
        let a = planejar(&c.ctx(), Hags, Acao::Aplicar).unwrap();
        let b = planejar(&c.ctx(), Telemetria, Acao::Aplicar).unwrap();
        assert_ne!(a.id, b.id);
        for id in [&a.id, &b.id] {
            assert_eq!(id.len(), 32);
            assert!(id.bytes().all(|x| x.is_ascii_hexdigit()));
        }
        let json = serde_json::to_string(&a).unwrap();
        for proibido in ["SYSTEM", "SOFTWARE", "HwSchMode", "caminho", "valor", "HKLM"] {
            assert!(!json.contains(proibido), "{proibido}: {json}");
        }
        assert!(json.contains("\"item\":\"hags\"") && json.contains("\"acao\":\"aplicar\""));
    }

    #[test]
    fn risco_alto_pede_confirmacao_que_nasce_desmarcada_e_medio_nao() {
        let c = Cen::novo(Comportamento::Aprovado);
        for i in [VbsHvci, MitigacoesCpu] {
            let p = planejar(&c.ctx(), i, Acao::Aplicar).unwrap();
            assert!(p.exige_confirmacao && !p.confirmado, "{i:?}");
            assert!(p.aviso.is_some());
        }
        for i in [Telemetria, Hags] {
            let p = planejar(&c.ctx(), i, Acao::Aplicar).unwrap();
            assert!(!p.exige_confirmacao && !p.confirmado && p.aviso.is_none(), "{i:?}");
        }
    }

    #[test]
    fn risco_alto_sem_confirmar_nao_chama_o_uac_nem_gasta_o_plano() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar(&c.ctx(), VbsHvci, Acao::Aplicar).unwrap();
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("confirmação"));
        assert_eq!(c.pedidos(), 0);
        assert_eq!(c.valor(VbsHvci, 0), None);
        assert!(confirmar_plano(&c.ctx(), &p.id).unwrap().confirmado);
        let r = executar(&c.ctx(), &p.id).unwrap();
        assert_eq!(r.estado, EstadoAcao::Aplicado);
        assert_eq!((c.valor(VbsHvci, 0), c.valor(VbsHvci, 1)), (Some(0), Some(0)));
    }

    #[test]
    fn uac_aprovado_aplica_so_apos_a_leitura_confirmar_e_depois_desfaz_chave_que_nao_existia() {
        let c = Cen::novo(Comportamento::Aprovado);
        let r = c.rodar(Telemetria, Acao::Aplicar).unwrap();
        assert_eq!((r.estado, r.vale_apos_reiniciar), (EstadoAcao::Aplicado, false));
        assert_eq!(c.valor(Telemetria, 0), Some(0));
        let rid = r.registro_id.unwrap();
        assert_eq!(c.estado_do_registro(rid), EstadoRegistro::Aplicado);
        // O pedido que foi ao processo elevado só tinha lista fechada
        assert_eq!(c.el.pedidos.lock().unwrap()[0].argumentos()[1..4], ["aplicar", "telemetria", "-"]);
        let l = listar(&c.ctx());
        let it = l.itens.iter().find(|i| i.item == Telemetria).unwrap();
        assert!(it.aplicado && it.registro_id == Some(rid));

        let d = c.rodar(Telemetria, Acao::Desfazer).unwrap();
        assert_eq!(d.estado, EstadoAcao::Desfeito);
        assert_eq!(c.valor(Telemetria, 0), None, "a chave não existia: volta a não existir");
        assert_eq!(c.estado_do_registro(rid), EstadoRegistro::Desfeito);
        assert!(planejar(&c.ctx(), Telemetria, Acao::Desfazer).is_err(), "já desfeito");
    }

    #[test]
    fn desfazer_restaura_o_valor_anterior_que_existia() {
        let c = Cen::novo(Comportamento::Aprovado);
        let e = itens::definicao(Telemetria).entradas[0];
        c.reg.definir(e.caminho, e.nome, 3);
        c.rodar(Telemetria, Acao::Aplicar).unwrap();
        assert_eq!(c.valor(Telemetria, 0), Some(0));
        c.rodar(Telemetria, Acao::Desfazer).unwrap();
        assert_eq!(c.valor(Telemetria, 0), Some(3));
    }

    #[test]
    fn uac_negado_nao_muda_nada_e_da_para_tentar_de_novo() {
        let c = Cen::novo(Comportamento::Negado);
        let r = c.rodar(Hags, Acao::Aplicar).unwrap();
        assert_eq!(r.estado, EstadoAcao::Negado);
        assert!(r.motivo.unwrap().contains("Nada foi alterado"));
        assert_eq!(c.valor(Hags, 0), None);
        assert!(r.registro_id.is_none());
        let l = listar(&c.ctx());
        let it = l.itens.iter().find(|i| i.item == Hags).unwrap();
        assert!(!it.aplicado && it.registro_id.is_none() && !it.reinicio_pendente);
        // Tentar de novo, agora aprovado
        *c.el.comportamento.lock().unwrap() = Comportamento::Aprovado;
        assert_eq!(c.rodar(Hags, Acao::Aplicar).unwrap().estado, EstadoAcao::Aplicado);
    }

    #[test]
    fn negar_o_uac_no_desfazer_mantem_aplicado_e_desfazivel() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.rodar(Telemetria, Acao::Aplicar).unwrap();
        *c.el.comportamento.lock().unwrap() = Comportamento::Negado;
        assert_eq!(c.rodar(Telemetria, Acao::Desfazer).unwrap().estado, EstadoAcao::Negado);
        assert_eq!(c.valor(Telemetria, 0), Some(0));
        *c.el.comportamento.lock().unwrap() = Comportamento::Aprovado;
        assert_eq!(c.rodar(Telemetria, Acao::Desfazer).unwrap().estado, EstadoAcao::Desfeito);
    }

    #[test]
    fn falha_ao_aplicar_nao_marca_aplicado() {
        let c = Cen::novo(Comportamento::FalhaAoAplicar);
        let r = c.rodar(Telemetria, Acao::Aplicar).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(r.motivo.unwrap().contains("acesso negado"));
        assert_eq!(c.valor(Telemetria, 0), None);
        assert!(r.registro_id.is_none());
        let l = listar(&c.ctx());
        assert!(!l.itens[0].aplicado && l.itens[0].registro_id.is_none());
    }

    #[test]
    fn leitura_que_nao_confirma_nao_vira_aplicado() {
        let c = Cen::novo(Comportamento::NaoConfirma);
        let r = c.rodar(Hags, Acao::Aplicar).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(r.motivo.unwrap().contains("não confirmou"));
        assert!(!r.vale_apos_reiniciar);
        let rid = registro::ultimo_desfazivel_de(&travar(&c.db), TipoRegistro::Avancado, "hags").unwrap();
        assert!(rid.is_none(), "o registro virou falhou: não oferece Desfazer");
    }

    #[test]
    fn elevacao_que_nao_abre_diz_que_nada_mudou() {
        let c = Cen::novo(Comportamento::NaoAbre);
        let r = c.rodar(Hags, Acao::Aplicar).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(r.motivo.unwrap().contains("PowerShell ausente"));
        assert_eq!(c.valor(Hags, 0), None);
    }

    #[test]
    fn aplicacao_pela_metade_continua_desfazivel_e_o_desfazer_restaura() {
        let c = Cen::novo(Comportamento::Parcial);
        let r = c.rodar(VbsHvci, Acao::Aplicar).unwrap();
        assert_eq!(r.estado, EstadoAcao::Falhou);
        assert!(r.motivo.unwrap().contains("Desfazer"));
        let rid = r.registro_id.unwrap();
        assert_eq!(c.estado_do_registro(rid), EstadoRegistro::Pendente);
        assert_eq!((c.valor(VbsHvci, 0), c.valor(VbsHvci, 1)), (Some(0), None));
        let it = listar(&c.ctx()).itens.into_iter().find(|i| i.item == VbsHvci).unwrap();
        assert!(!it.aplicado && it.registro_id == Some(rid));
        *c.el.comportamento.lock().unwrap() = Comportamento::Aprovado;
        assert_eq!(c.rodar(VbsHvci, Acao::Desfazer).unwrap().estado, EstadoAcao::Desfeito);
        assert_eq!((c.valor(VbsHvci, 0), c.valor(VbsHvci, 1)), (None, None));
    }

    #[test]
    fn vale_apos_reiniciar_ate_o_boot_mudar() {
        let mut c = Cen::novo(Comportamento::Aprovado);
        let r = c.rodar(Hags, Acao::Aplicar).unwrap();
        assert!(r.vale_apos_reiniciar);
        let hags = |c: &Cen| listar(&c.ctx()).itens.into_iter().find(|i| i.item == Hags).unwrap();
        assert!(hags(&c).reinicio_pendente);
        c.boot += 60;
        assert!(hags(&c).reinicio_pendente, "variação pequena do horário de boot não é reinício");
        c.boot += 3_600;
        let h = hags(&c);
        assert!(h.aplicado && !h.reinicio_pendente, "depois de reiniciar");
        assert!(h.registro_id.is_some(), "o Desfazer continua");
        // Item que vale na hora nunca fica pendente
        c.rodar(Telemetria, Acao::Aplicar).unwrap();
        let t = listar(&c.ctx()).itens.into_iter().find(|i| i.item == Telemetria).unwrap();
        assert!(!t.reinicio_pendente);
    }

    #[test]
    fn mitigacoes_tambem_valem_apos_reiniciar() {
        let c = Cen::novo(Comportamento::Aprovado);
        let r = c.rodar(MitigacoesCpu, Acao::Aplicar).unwrap();
        assert!(r.vale_apos_reiniciar);
        assert_eq!((c.valor(MitigacoesCpu, 0), c.valor(MitigacoesCpu, 1)), (Some(3), Some(3)));
    }

    #[test]
    fn plano_e_de_uso_unico_expira_e_id_forjado_e_recusado() {
        let mut c = Cen::novo(Comportamento::Aprovado);
        let p = planejar(&c.ctx(), Hags, Acao::Aplicar).unwrap();
        executar(&c.ctx(), &p.id).unwrap();
        assert!(executar(&c.ctx(), &p.id).is_err(), "o mesmo plano não roda duas vezes");
        assert_eq!(c.pedidos(), 1);

        let p = planejar(&c.ctx(), Telemetria, Acao::Aplicar).unwrap();
        c.agora += VALIDADE_PLANO_SEGUNDOS + 1;
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("expirou"));
        assert!(confirmar_plano(&c.ctx(), &p.id).is_err());

        for forjado in ["", "hags", "../../etc", "0123456789abcdef0123456789abcdef", "aplicar hags"] {
            assert!(executar(&c.ctx(), forjado).is_err(), "{forjado:?}");
            assert!(confirmar_plano(&c.ctx(), forjado).is_err(), "{forjado:?}");
        }
        assert_eq!(c.pedidos(), 1);
    }

    #[test]
    fn novo_plano_do_mesmo_item_invalida_o_anterior() {
        let c = Cen::novo(Comportamento::Aprovado);
        let a = planejar(&c.ctx(), Hags, Acao::Aplicar).unwrap();
        let b = planejar(&c.ctx(), Hags, Acao::Aplicar).unwrap();
        assert!(executar(&c.ctx(), &a.id).is_err());
        assert!(executar(&c.ctx(), &b.id).is_ok());
    }

    #[test]
    fn item_ja_aplicado_indisponivel_ou_com_valor_estranho_nao_gera_plano() {
        let c = Cen::novo(Comportamento::Aprovado);
        c.rodar(Hags, Acao::Aplicar).unwrap();
        assert!(planejar(&c.ctx(), Hags, Acao::Aplicar).unwrap_err().contains("já está aplicado"));

        c.reg.definir("SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity", "Locked", 1);
        let e = planejar(&c.ctx(), VbsHvci, Acao::Aplicar).unwrap_err();
        assert!(e.contains("Indisponível") && e.contains("BIOS"));
        let it = listar(&c.ctx()).itens.into_iter().find(|i| i.item == VbsHvci).unwrap();
        assert!(it.indisponivel.unwrap().contains("BIOS"));

        let t = itens::definicao(Telemetria).entradas[0];
        c.reg.definir(t.caminho, t.nome, 77);
        assert!(planejar(&c.ctx(), Telemetria, Acao::Aplicar).unwrap_err().contains("fora do esperado"));
        assert_eq!(c.pedidos(), 1, "só o primeiro Hags chegou ao UAC");
    }

    #[test]
    fn indisponivel_depois_do_plano_e_barrado_na_execucao() {
        let c = Cen::novo(Comportamento::Aprovado);
        let p = planejar(&c.ctx(), VbsHvci, Acao::Aplicar).unwrap();
        confirmar_plano(&c.ctx(), &p.id).unwrap();
        c.reg.definir("SOFTWARE\\Policies\\Microsoft\\Windows\\DeviceGuard", "EnableVirtualizationBasedSecurity", 1);
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("política"));
        assert_eq!(c.pedidos(), 0);
    }

    #[test]
    fn desfazer_sem_registro_ou_de_item_que_falhou_e_recusado() {
        let c = Cen::novo(Comportamento::Negado);
        assert!(planejar(&c.ctx(), Hags, Acao::Desfazer).is_err());
        c.rodar(Hags, Acao::Aplicar).unwrap();
        assert!(planejar(&c.ctx(), Hags, Acao::Desfazer).is_err(), "negado virou falhou: nada a desfazer");
    }

    #[test]
    fn so_uma_acao_por_vez_e_a_fase_aparece_durante_a_espera() {
        let c = Cen::novo(Comportamento::Aprovado);
        // Durante o UAC a fase é AguardandoPermissao
        let vistas = Arc::new(Mutex::new(Vec::new()));
        let (f, v) = (c.fase.clone(), vistas.clone());
        *c.el.durante.lock().unwrap() = Some(Box::new(move || v.lock().unwrap().push(*f.lock().unwrap())));
        c.rodar(Hags, Acao::Aplicar).unwrap();
        assert_eq!(*vistas.lock().unwrap(), vec![Fase::AguardandoPermissao { item: Hags }]);
        assert_eq!(*c.fase.lock().unwrap(), Fase::Ocioso, "solta ao terminar");

        // Com outra ação esperando, executar recusa sem pedir o UAC nem gastar o plano
        let p = planejar(&c.ctx(), Telemetria, Acao::Aplicar).unwrap();
        *c.fase.lock().unwrap() = Fase::AguardandoPermissao { item: Hags };
        assert!(executar(&c.ctx(), &p.id).unwrap_err().contains("esperando permissão"));
        assert_eq!(c.pedidos(), 1);
        assert_eq!(listar(&c.ctx()).fase, Fase::AguardandoPermissao { item: Hags });
        *c.fase.lock().unwrap() = Fase::Ocioso;
        assert!(executar(&c.ctx(), &p.id).is_ok(), "o plano continuava valendo");
    }

    #[test]
    fn fase_serializa_para_a_tela() {
        assert_eq!(serde_json::to_string(&Fase::Ocioso).unwrap(), r#"{"tipo":"ocioso"}"#);
        assert_eq!(
            serde_json::to_string(&Fase::AguardandoPermissao { item: Hags }).unwrap(),
            r#"{"tipo":"aguardando_permissao","item":"hags"}"#
        );
    }

    #[test]
    fn fora_do_windows_nao_ha_itens_nem_plano() {
        for so in [So::MacOs, So::Outro] {
            let mut c = Cen::novo(Comportamento::Aprovado);
            c.so = so;
            let l = listar(&c.ctx());
            assert!(!l.disponivel && l.itens.is_empty() && l.mitos.is_empty());
            assert_eq!(l.motivo, Some("Só Windows."));
            assert!(planejar(&c.ctx(), Hags, Acao::Aplicar).is_err());
            assert!(executar(&c.ctx(), "x").is_err());
            assert_eq!(c.pedidos(), 0);
        }
    }

    #[test]
    fn no_windows_lista_4_itens_na_ordem_e_5_mitos() {
        let c = Cen::novo(Comportamento::Aprovado);
        let l = listar(&c.ctx());
        assert!(l.disponivel && l.motivo.is_none());
        assert_eq!(l.itens.iter().map(|i| i.item).collect::<Vec<_>>(), ItemAvancado::TODOS.to_vec());
        assert_eq!(l.mitos.len(), 5);
        assert!(l.itens.iter().all(|i| !i.aplicado && i.registro_id.is_none() && i.indisponivel.is_none()));
        assert_eq!(l.itens[2].risco, Risco::Alto);
    }

    #[test]
    fn desfazer_generico_nao_toca_em_registro_do_avancado() {
        let c = Cen::novo(Comportamento::Aprovado);
        let rid = c.rodar(Telemetria, Acao::Aplicar).unwrap().registro_id.unwrap();
        let (s, i) = (SistemaFalso::default(), InicializacaoFalsa::default());
        let ctx = CtxDesfazer { sis: &s, ini: &i, db: &c.db, so: So::Windows };
        assert!(desfazer::desfazer_registro(&ctx, rid).unwrap().falhas.len() == 1);
        assert_eq!(c.valor(Telemetria, 0), Some(0), "continua aplicado");
        assert_eq!(c.estado_do_registro(rid), EstadoRegistro::Aplicado);
    }

    #[test]
    fn registro_do_avancado_some_com_30_dias_junto_com_a_marca_de_boot() {
        let c = Cen::novo(Comportamento::Aprovado);
        let rid = c.rodar(Hags, Acao::Aplicar).unwrap().registro_id.unwrap();
        assert!(registro::boot_do_registro(&travar(&c.db), rid).unwrap().is_some());
        registro::purgar(&travar(&c.db), c.agora + registro::RETENCAO_SEGUNDOS + 1).unwrap();
        assert!(registro::buscar(&travar(&c.db), rid).unwrap().is_none());
        assert!(registro::boot_do_registro(&travar(&c.db), rid).unwrap().is_none());
    }

    #[test]
    fn nenhum_perfil_inclui_item_do_avancado() {
        use crate::otimizacoes::perfis::{ItemPerfil, perfis};
        use crate::otimizacoes::tipos::Ajuste;
        let textos: Vec<&str> = ItemAvancado::TODOS.iter().map(|i| i.texto()).collect();
        for so in [So::Windows, So::MacOs, So::Outro] {
            for p in perfis(so) {
                let json = serde_json::to_string(&p.itens).unwrap();
                for t in &textos {
                    assert!(!json.contains(t), "{:?} {so:?} inclui {t}", p.id);
                }
            }
        }
        // E a tela não consegue pedir um deles por perfil: o tipo do item de perfil não os conhece
        for t in &textos {
            assert!(serde_json::from_str::<ItemPerfil>(&format!(r#"{{"tipo":"ajuste","ajuste":"{t}"}}"#)).is_err());
            assert!(serde_json::from_str::<ItemPerfil>(&format!(r#"{{"tipo":"{t}"}}"#)).is_err());
            assert!(Ajuste::de_texto(t).is_none());
        }
    }
}
