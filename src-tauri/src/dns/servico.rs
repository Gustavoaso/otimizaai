//! Fluxo do DNS (RN24c.2, RN07): listar os adaptadores, trocar com a contagem de 60 s, "Manter",
//! "Voltar agora" e Desfazer. A tela manda só o GUID do adaptador (devolvido pela própria lista) e
//! um servidor da lista fechada. Um adaptador por vez: a sessão é única e checada e gravada sob o
//! mesmo lock, sem `await` no meio. "Aplicado" só vale se a releitura do DNS confirmar.

use super::elevado::{Canal, EstadoElevado, MotivoVolta};
use super::interfaces::LeitorDns;
use super::regras::{Adaptador, AcaoDns, ConfigDns, PedidoDns, SEGUNDOS_CONTAGEM, Servidor, guid_valido};
use crate::historico::db::Db;
use crate::otimizacoes::avancado::elevacao::ResultadoElevacao;
use crate::otimizacoes::avancado::servico::novo_id;
use crate::otimizacoes::registro::{self, EstadoRegistro, TipoRegistro, travar};
use crate::otimizacoes::tipos::So;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

/// Pede o administrador e espera o processo elevado terminar (na troca, até o fim dos 60 s)
pub trait ElevadorDns: Send + Sync {
    fn executar(&self, pedido: &PedidoDns) -> ResultadoElevacao;
}

/// O que o registro guarda para o Desfazer (RN20): o valor anterior e o servidor pedido
#[derive(Debug, Serialize, Deserialize)]
struct DadosRegistro {
    anterior: ConfigDns,
    novo: Servidor,
}

#[derive(Debug, Clone)]
pub struct Sessao {
    pub id: String,
    pub guid: String,
    pub acao: AcaoDns,
    /// Só no Aplicar
    pub servidor: Option<Servidor>,
    /// Aplicar: o valor a devolver. Desfazer: o valor a restaurar
    pub anterior: ConfigDns,
    pub registro_id: i64,
}

#[derive(Default)]
pub struct EstadoDns {
    /// Uma troca por vez em todos os adaptadores (RN24c.2)
    sessao: Mutex<Option<Sessao>>,
    /// O que aconteceu na última troca de cada adaptador, até a tela dispensar
    finais: Mutex<HashMap<String, EstadoAdaptador>>,
}

pub struct Contexto<'a> {
    pub leitor: &'a dyn LeitorDns,
    pub elevador: &'a dyn ElevadorDns,
    pub canal: &'a Canal,
    pub db: &'a Mutex<Db>,
    pub estado: &'a EstadoDns,
    pub so: So,
    pub agora: i64,
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível gravar o registro: {e}")
}

fn travar_mapa<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- O que a tela vê ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Motivo {
    /// Passaram os 60 s sem "Manter"
    Tempo,
    VoltarAgora,
    /// O app foi fechado e, ao reabrir, a leitura já mostra o valor anterior
    Reaberto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum EstadoAdaptador {
    Livre,
    /// O UAC está aberto (ou o Desfazer está sendo aplicado): nada mudou ainda
    AguardandoPermissao { acao: &'static str, servidor: Option<&'static str> },
    /// A troca foi aplicada e a contagem corre. `lido_confirma`: a releitura bate com o pedido
    Contando { servidor: &'static str, restante_s: u64, lido_confirma: bool, volta_para: String },
    Mantido { anterior: String },
    VoltouSozinho { motivo: Motivo, anterior: String },
    /// O app fechou no meio e o DNS ainda não voltou: só "Desfazer"
    Pendente { anterior: String },
    Negado { atual: String },
    NaoConfirmou { esperado: String, lido: String, termo: String },
    Falhou { motivo: String },
    Desfeito { anterior: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfigVisivel {
    pub rotulo: String,
    /// A opção da lista fechada que já está valendo; `None` = manual de outra origem
    pub servidor: Option<Servidor>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdaptadorVisivel {
    /// Id que a tela devolve: o GUID do Windows
    pub id: String,
    pub nome: String,
    pub descricao: String,
    /// `None` = o valor não pôde ser lido ou não cabe no que o app guarda; veja `bloqueio`
    pub atual: Option<ConfigVisivel>,
    pub bloqueio: Option<String>,
    pub estado: EstadoAdaptador,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServidorVisivel {
    pub servidor: Servidor,
    pub nome: &'static str,
    pub enderecos: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErroLeitura {
    pub motivo: String,
    pub termo: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListaDns {
    pub disponivel: bool,
    pub motivo: Option<&'static str>,
    pub erro: Option<ErroLeitura>,
    pub servidores: Vec<ServidorVisivel>,
    pub adaptadores: Vec<AdaptadorVisivel>,
    pub pendentes: usize,
    /// Adaptador com troca em andamento: os outros ficam travados
    pub em_andamento: Option<String>,
    pub segundos_contagem: u64,
}

fn servidores_visiveis() -> Vec<ServidorVisivel> {
    Servidor::TODOS
        .into_iter()
        .map(|s| ServidorVisivel { servidor: s, nome: s.nome(), enderecos: s.enderecos().iter().map(|e| e.to_string()).collect() })
        .collect()
}

fn vazia(disponivel: bool, motivo: Option<&'static str>, erro: Option<ErroLeitura>) -> ListaDns {
    ListaDns { disponivel, motivo, erro, servidores: servidores_visiveis(), adaptadores: vec![], pendentes: 0, em_andamento: None, segundos_contagem: SEGUNDOS_CONTAGEM }
}

fn registro_do_adaptador(ctx: &Contexto, guid: &str) -> Option<(registro::Registro, DadosRegistro)> {
    let r = registro::ultimo_desfazivel_de(&travar(ctx.db), TipoRegistro::Dns, guid).ok().flatten()?;
    let dados = serde_json::from_str::<DadosRegistro>(&r.anterior).ok()?;
    Some((r, dados))
}

fn estado_do_adaptador(ctx: &Contexto, a: &Adaptador, sessao: Option<&Sessao>) -> EstadoAdaptador {
    let atual = a.atual.as_ref().ok();
    if let Some(s) = sessao.filter(|s| s.guid == a.guid) {
        if let (AcaoDns::Aplicar, Some(servidor), Some(EstadoElevado::Contando { ate })) = (s.acao, s.servidor, ctx.canal.ler_estado(&s.id)) {
            return EstadoAdaptador::Contando {
                servidor: servidor.nome(),
                restante_s: ate.saturating_sub(ctx.agora.max(0) as u64).min(SEGUNDOS_CONTAGEM),
                lido_confirma: atual == Some(&servidor.config()),
                volta_para: s.anterior.rotulo(),
            };
        }
        return EstadoAdaptador::AguardandoPermissao { acao: s.acao.texto(), servidor: s.servidor.map(Servidor::nome) };
    }
    if let Some(final_) = travar_mapa(&ctx.estado.finais).get(&a.guid) {
        return final_.clone();
    }
    let Some((r, dados)) = registro_do_adaptador(ctx, &a.guid) else { return EstadoAdaptador::Livre };
    let anterior = dados.anterior.rotulo();
    match r.estado {
        // Pendente: o app fechou antes de saber. A leitura de agora decide entre "voltou sozinho" e "Pendente"
        EstadoRegistro::Pendente if atual == Some(&dados.anterior) => EstadoAdaptador::VoltouSozinho { motivo: Motivo::Reaberto, anterior },
        EstadoRegistro::Pendente => EstadoAdaptador::Pendente { anterior },
        EstadoRegistro::Aplicado if atual == Some(&dados.novo.config()) => EstadoAdaptador::Mantido { anterior },
        _ => EstadoAdaptador::Livre,
    }
}

pub fn listar(ctx: &Contexto) -> ListaDns {
    if ctx.so != So::Windows {
        return vazia(false, Some("Só no Windows."), None);
    }
    let lidos = match ctx.leitor.adaptadores() {
        Ok(l) => l,
        Err(e) => {
            return vazia(
                true,
                None,
                Some(ErroLeitura { motivo: "o Windows não devolveu a lista de adaptadores. Nada foi alterado.".into(), termo: format!("Get-DnsClientServerAddress · {e}") }),
            );
        }
    };
    let sessao = travar_mapa(&ctx.estado.sessao).clone();
    let adaptadores: Vec<AdaptadorVisivel> = lidos
        .iter()
        .map(|a| AdaptadorVisivel {
            id: a.guid.clone(),
            nome: a.nome.clone(),
            descricao: a.descricao.clone(),
            atual: a.atual.as_ref().ok().map(|c| ConfigVisivel { rotulo: c.rotulo(), servidor: c.servidor() }),
            bloqueio: a.atual.as_ref().err().map(|e| format!("O DNS atual não pode ser guardado para o Desfazer ({e}). Nada será alterado.")),
            estado: estado_do_adaptador(ctx, a, sessao.as_ref()),
        })
        .collect();
    let pendentes = adaptadores.iter().filter(|a| matches!(a.estado, EstadoAdaptador::Pendente { .. })).count();
    ListaDns {
        disponivel: true,
        motivo: None,
        erro: None,
        servidores: servidores_visiveis(),
        adaptadores,
        pendentes,
        em_andamento: sessao.map(|s| s.guid),
        segundos_contagem: SEGUNDOS_CONTAGEM,
    }
}

// ---- Começar ----

fn so_windows(ctx: &Contexto) -> Result<(), String> {
    if ctx.so == So::Windows { Ok(()) } else { Err("O DNS só pode ser trocado no Windows.".into()) }
}

fn achar(ctx: &Contexto, guid: &str) -> Result<Adaptador, String> {
    if !guid_valido(guid) {
        return Err("Adaptador desconhecido.".into());
    }
    ctx.leitor
        .adaptadores()
        .map_err(|e| format!("Não foi possível ler os adaptadores: {e}"))?
        .into_iter()
        .find(|a| a.guid == guid)
        .ok_or_else(|| "Esse adaptador não está mais disponível. Verifique de novo.".to_string())
}

/// Confere e ocupa a sessão sob o mesmo lock; só então grava o registro (RN20) e o devolve
fn reservar(ctx: &Contexto, sessao: impl FnOnce() -> Result<Sessao, String>) -> Result<Sessao, String> {
    let mut atual = travar_mapa(&ctx.estado.sessao);
    if atual.is_some() {
        return Err("Já existe uma troca de DNS em andamento. Espere terminar.".into());
    }
    let nova = sessao()?;
    *atual = Some(nova.clone());
    Ok(nova)
}

/// Pedido de troca: valida, grava o valor anterior como Pendente e ocupa a sessão. Quem chama
/// segue com `acompanhar` (que bloqueia até o fim da contagem)
pub fn iniciar_aplicar(ctx: &Contexto, guid: &str, servidor: &str) -> Result<Sessao, String> {
    so_windows(ctx)?;
    let servidor = Servidor::de_texto(servidor).ok_or("Esse servidor não está na lista.")?;
    let adaptador = achar(ctx, guid)?;
    let atual = adaptador.atual.clone().map_err(|e| format!("O DNS atual não pode ser guardado para o Desfazer ({e}). Nada foi alterado."))?;
    if let Some((r, dados)) = registro_do_adaptador(ctx, guid).filter(|(r, _)| r.estado == EstadoRegistro::Pendente) {
        if atual != dados.anterior {
            return Err("Este adaptador tem uma troca pendente. Use o Desfazer antes de trocar de novo.".into());
        }
        // Já voltou sozinho: o registro antigo não tem mais o que desfazer
        registro::marcar(&travar(ctx.db), r.id, EstadoRegistro::Desfeito).map_err(erro_db)?;
    }
    if servidor.config() == atual {
        return Err(format!("O adaptador já usa {}.", atual.rotulo()));
    }
    let nova = reservar(ctx, || {
        let json = serde_json::to_string(&DadosRegistro { anterior: atual.clone(), novo: servidor }).map_err(|e| e.to_string())?;
        // O valor anterior fica gravado ANTES de pedir o administrador (RN20)
        let registro_id = registro::gravar(&travar(ctx.db), ctx.agora, None, TipoRegistro::Dns, guid, &json).map_err(erro_db)?;
        Ok(Sessao { id: novo_id(), guid: guid.to_string(), acao: AcaoDns::Aplicar, servidor: Some(servidor), anterior: atual.clone(), registro_id })
    })?;
    travar_mapa(&ctx.estado.finais).remove(guid);
    Ok(nova)
}

/// Pedido de Desfazer: restaura o valor anterior guardado, com administrador, sem contagem
pub fn iniciar_desfazer(ctx: &Contexto, guid: &str) -> Result<Sessao, String> {
    so_windows(ctx)?;
    let adaptador = achar(ctx, guid)?;
    let (r, dados) = registro_do_adaptador(ctx, guid).ok_or("Não há o que desfazer neste adaptador (o app guarda por 30 dias).")?;
    let atual = adaptador.atual.clone().map_err(|e| format!("Não foi possível ler o DNS atual: {e}"))?;
    if atual == dados.anterior {
        return Err("O DNS já está no valor anterior.".into());
    }
    // Aplicado só se desfaz enquanto o DNS ainda é o que o app trocou; outro valor foi mudança de terceiros
    if r.estado == EstadoRegistro::Aplicado && atual != dados.novo.config() {
        return Err("O DNS foi mudado por outro meio depois da troca. O app não desfaz o que não aplicou.".into());
    }
    let nova = reservar(ctx, || Ok(Sessao { id: novo_id(), guid: guid.to_string(), acao: AcaoDns::Desfazer, servidor: None, anterior: dados.anterior.clone(), registro_id: r.id }))?;
    travar_mapa(&ctx.estado.finais).remove(guid);
    Ok(nova)
}

// ---- Acompanhar até o fim ----

/// Solta a sessão ao sair de escopo, mesmo se algo falhar no meio
struct LiberaSessao<'a>(&'a Mutex<Option<Sessao>>);

impl Drop for LiberaSessao<'_> {
    fn drop(&mut self) {
        *travar_mapa(self.0) = None;
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decisao {
    /// Novo estado do registro; `None` = continua Pendente (ou como estava)
    pub registro: Option<EstadoRegistro>,
    pub final_: Option<EstadoAdaptador>,
}

fn erro_do_elevado(r: &ResultadoElevacao, elevado: Option<&EstadoElevado>) -> Option<String> {
    match (r, elevado) {
        (ResultadoElevacao::NaoIniciou(m), _) => Some(m.clone()),
        (ResultadoElevacao::Executado { erro: Some(e) }, _) => Some(e.clone()),
        (_, Some(EstadoElevado::Falhou { erro })) => Some(erro.clone()),
        _ => None,
    }
}

fn termo(erro: Option<String>) -> String {
    format!("Get-DnsClientServerAddress · {}", erro.unwrap_or_else(|| "valor diferente".into()))
}

/// Decide o que dizer depois que o processo elevado terminou. A verdade é a releitura do DNS
/// (`lido`), nunca o que o processo disse (RN24c.2)
pub fn decidir(s: &Sessao, r: &ResultadoElevacao, elevado: Option<&EstadoElevado>, lido: Option<&ConfigDns>) -> Decisao {
    let erro = erro_do_elevado(r, elevado);
    let negado = matches!(r, ResultadoElevacao::Negado);
    match (s.acao, s.servidor) {
        (AcaoDns::Aplicar, Some(servidor)) => {
            let novo = servidor.config();
            if negado {
                let atual = lido.unwrap_or(&s.anterior).rotulo();
                return Decisao { registro: Some(EstadoRegistro::Falhou), final_: Some(EstadoAdaptador::Negado { atual }) };
            }
            let Some(lido) = lido else {
                let motivo = "Não foi possível ler o DNS para conferir a troca. Se ele mudou, use o Desfazer.".to_string();
                return Decisao { registro: None, final_: Some(EstadoAdaptador::Falhou { motivo }) };
            };
            let anterior = s.anterior.rotulo();
            if *lido == novo && elevado == Some(&EstadoElevado::Mantido) {
                Decisao { registro: Some(EstadoRegistro::Aplicado), final_: None }
            } else if *lido == s.anterior {
                match elevado {
                    Some(EstadoElevado::Devolvido { motivo }) => Decisao {
                        registro: Some(EstadoRegistro::Desfeito),
                        final_: Some(EstadoAdaptador::VoltouSozinho {
                            motivo: if *motivo == MotivoVolta::Tempo { Motivo::Tempo } else { Motivo::VoltarAgora },
                            anterior,
                        }),
                    },
                    // Nada mudou e ninguém devolveu: a troca não aconteceu
                    _ => Decisao {
                        registro: Some(EstadoRegistro::Falhou),
                        final_: Some(EstadoAdaptador::NaoConfirmou { esperado: novo.rotulo(), lido: lido.rotulo(), termo: termo(erro) }),
                    },
                }
            } else {
                // Ficou num valor que o app não esperava: continua Pendente, com Desfazer
                Decisao { registro: None, final_: None }
            }
        }
        (AcaoDns::Desfazer, _) => {
            if negado {
                return Decisao { registro: None, final_: Some(EstadoAdaptador::Negado { atual: lido.map_or_else(|| "não lido".to_string(), ConfigDns::rotulo) }) };
            }
            match lido {
                Some(l) if *l == s.anterior => Decisao { registro: Some(EstadoRegistro::Desfeito), final_: Some(EstadoAdaptador::Desfeito { anterior: s.anterior.rotulo() }) },
                Some(l) => Decisao {
                    registro: None,
                    final_: Some(EstadoAdaptador::NaoConfirmou { esperado: s.anterior.rotulo(), lido: l.rotulo(), termo: termo(erro) }),
                },
                None => Decisao {
                    registro: None,
                    final_: Some(EstadoAdaptador::Falhou { motivo: "Não foi possível ler o DNS para conferir o Desfazer.".into() }),
                },
            }
        }
        // Aplicar sem servidor: nunca nasce de `iniciar_aplicar`
        (AcaoDns::Aplicar, None) => Decisao { registro: Some(EstadoRegistro::Falhou), final_: Some(EstadoAdaptador::Falhou { motivo: "Pedido incoerente.".into() }) },
    }
}

/// Roda o processo elevado e espera. Bloqueia até a contagem acabar: chame fora da thread da interface
pub fn acompanhar(ctx: &Contexto, s: &Sessao) {
    let _libera = LiberaSessao(&ctx.estado.sessao);
    ctx.canal.limpar(&s.id);
    let pedido = match s.acao {
        AcaoDns::Aplicar => s.servidor.ok_or_else(|| "Pedido incoerente.".to_string()).and_then(|sv| PedidoDns::aplicar(&s.guid, sv, s.anterior.clone(), &s.id)),
        AcaoDns::Desfazer => PedidoDns::desfazer(&s.guid, s.anterior.clone(), &s.id),
    };
    let (registro, final_) = match pedido {
        Err(motivo) => (Some(EstadoRegistro::Falhou), Some(EstadoAdaptador::Falhou { motivo })),
        Ok(pedido) => {
            let r = ctx.elevador.executar(&pedido);
            let elevado = ctx.canal.ler_estado(&s.id);
            let lido = ctx.leitor.adaptadores().ok().and_then(|v| v.into_iter().find(|a| a.guid == s.guid)).and_then(|a| a.atual.ok());
            let d = decidir(s, &r, elevado.as_ref(), lido.as_ref());
            (d.registro, d.final_)
        }
    };
    ctx.canal.limpar(&s.id);
    if let Some(novo) = registro {
        let _ = registro::marcar(&travar(ctx.db), s.registro_id, novo);
    }
    if let Some(f) = final_ {
        travar_mapa(&ctx.estado.finais).insert(s.guid.clone(), f);
    }
}

// ---- Durante a contagem ----

/// A sessão do adaptador, só se a contagem de uma troca está correndo agora
fn contagem_ativa(ctx: &Contexto, atual: &Option<Sessao>, guid: &str) -> Result<Sessao, String> {
    let s = atual.as_ref().filter(|s| s.guid == guid && s.acao == AcaoDns::Aplicar).ok_or("Não há troca de DNS esperando por você neste adaptador.")?;
    match ctx.canal.ler_estado(&s.id) {
        Some(EstadoElevado::Contando { ate }) if (ctx.agora.max(0) as u64) < ate => Ok(s.clone()),
        _ => Err("A contagem de 60 s não está correndo (acabou ou ainda não começou).".into()),
    }
}

/// "Manter": só se a releitura confirma o valor pedido
pub fn manter(ctx: &Contexto, guid: &str) -> Result<(), String> {
    let sessao = travar_mapa(&ctx.estado.sessao);
    let s = contagem_ativa(ctx, &sessao, guid)?;
    let servidor = s.servidor.ok_or("Pedido incoerente.")?;
    let adaptador = achar(ctx, guid)?;
    if adaptador.atual.as_ref().ok() != Some(&servidor.config()) {
        return Err("A leitura do DNS não confirma a troca. Use Voltar agora.".into());
    }
    ctx.canal.sinalizar(&s.id, super::elevado::Sinal::Manter)
}

/// "Voltar agora": o processo elevado devolve o valor anterior sem esperar o fim da contagem
pub fn voltar_agora(ctx: &Contexto, guid: &str) -> Result<(), String> {
    let sessao = travar_mapa(&ctx.estado.sessao);
    let s = contagem_ativa(ctx, &sessao, guid)?;
    ctx.canal.sinalizar(&s.id, super::elevado::Sinal::Voltar)
}

/// "Tentar de novo": some a mensagem da última tentativa; um Pendente que já voltou sozinho é encerrado
pub fn dispensar(ctx: &Contexto, guid: &str) -> Result<(), String> {
    if !guid_valido(guid) {
        return Err("Adaptador desconhecido.".into());
    }
    if travar_mapa(&ctx.estado.sessao).as_ref().is_some_and(|s| s.guid == guid) {
        return Err("Há uma troca em andamento neste adaptador.".into());
    }
    travar_mapa(&ctx.estado.finais).remove(guid);
    if let (Ok(a), Some((r, dados))) = (achar(ctx, guid), registro_do_adaptador(ctx, guid)) {
        if r.estado == EstadoRegistro::Pendente && a.atual.as_ref().ok() == Some(&dados.anterior) {
            registro::marcar(&travar(ctx.db), r.id, EstadoRegistro::Desfeito).map_err(erro_db)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::elevado::{self, Sinal};
    use super::super::interfaces::teste::{DnsFalso, GUID, OUTRO, TempoFalso, adaptador, pasta};
    use super::*;
    use crate::otimizacoes::ajustes::teste::db;
    use std::sync::Arc;

    #[derive(Clone, Copy, PartialEq)]
    enum Modo {
        Aprovado,
        Negado,
        /// O processo "termina bem" mas nada mudou
        NaoConfirma,
    }

    struct ElevadorFalso {
        dns: Arc<DnsFalso>,
        canal: Canal,
        tempo: Arc<TempoFalso>,
        modo: Mutex<Modo>,
        pedidos: Mutex<Vec<PedidoDns>>,
    }

    impl ElevadorDns for ElevadorFalso {
        fn executar(&self, pedido: &PedidoDns) -> ResultadoElevacao {
            self.pedidos.lock().unwrap().push(pedido.clone());
            match *self.modo.lock().unwrap() {
                Modo::Negado => ResultadoElevacao::Negado,
                Modo::NaoConfirma => ResultadoElevacao::Executado { erro: None },
                Modo::Aprovado => {
                    // Passa pela linha de comando de verdade: o que o processo elevado receberia
                    let recebido = PedidoDns::de_argumentos(&pedido.argumentos()[1..]).unwrap();
                    let r = elevado::executar_pedido(&recebido, &*self.dns, &*self.dns, &self.canal, &*self.tempo);
                    ResultadoElevacao::Executado { erro: r.err() }
                }
            }
        }
    }

    struct Cen {
        dns: Arc<DnsFalso>,
        el: ElevadorFalso,
        canal: Canal,
        db: Mutex<Db>,
        estado: EstadoDns,
        tempo: Arc<TempoFalso>,
        so: So,
    }

    fn manual() -> ConfigDns {
        ConfigDns::Manual(vec!["192.168.0.1".parse().unwrap()])
    }

    impl Cen {
        fn novo(wifi: ConfigDns, modo: Modo) -> Self {
            let dns = Arc::new(DnsFalso::novo(vec![adaptador(GUID, 12, wifi), adaptador(OUTRO, 5, manual())]));
            let tempo = Arc::new(TempoFalso::novo());
            let p = pasta();
            let el = ElevadorFalso { dns: dns.clone(), canal: Canal::em(p.clone()), tempo: tempo.clone(), modo: Mutex::new(modo), pedidos: Mutex::new(vec![]) };
            Cen { dns, el, canal: Canal::em(p), db: db(), estado: EstadoDns::default(), tempo, so: So::Windows }
        }

        fn ctx(&self) -> Contexto<'_> {
            // O "agora" do app acompanha o relógio falso, em segundos
            Contexto { leitor: &*self.dns, elevador: &self.el, canal: &self.canal, db: &self.db, estado: &self.estado, so: self.so, agora: (*self.tempo.ms.lock().unwrap() / 1000) as i64 }
        }

        fn estado_de(&self, guid: &str) -> EstadoAdaptador {
            listar(&self.ctx()).adaptadores.into_iter().find(|a| a.id == guid).unwrap().estado
        }

        fn trocar(&self, guid: &str, servidor: &str) -> Result<(), String> {
            let c = self.ctx();
            let s = iniciar_aplicar(&c, guid, servidor)?;
            acompanhar(&c, &s);
            Ok(())
        }

        fn registro(&self) -> EstadoRegistro {
            registro::ultimo_desfazivel_de(&travar(&self.db), TipoRegistro::Dns, GUID).unwrap().map_or(EstadoRegistro::Desfeito, |r| r.estado)
        }
    }

    #[test]
    fn sem_manter_volta_sozinho_e_a_tela_diz_voltou_sozinho_nao_pendente() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        c.trocar(GUID, "cloudflare").unwrap();
        assert_eq!(c.dns.config_de(GUID), ConfigDns::Automatico);
        assert_eq!(c.estado_de(GUID), EstadoAdaptador::VoltouSozinho { motivo: Motivo::Tempo, anterior: "Automático (DHCP)".into() });
        assert!(listar(&c.ctx()).em_andamento.is_none(), "a sessão foi solta");
        assert_eq!(listar(&c.ctx()).pendentes, 0);
        // Só o adaptador pedido foi tocado e o registro não oferece mais Desfazer
        assert!(c.dns.escritas.lock().unwrap().iter().all(|(i, _)| *i == 12));
        assert!(!c.registro().desfazivel());
    }

    #[test]
    fn manter_durante_a_contagem_confirma_pela_leitura_e_guarda_para_o_desfazer() {
        let c = Cen::novo(manual(), Modo::Aprovado);
        let visto = Arc::new(Mutex::new(vec![]));
        let (visto2, c2) = (visto.clone(), &c as *const Cen as usize);
        let inicio = *c.tempo.ms.lock().unwrap();
        *c.tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
            // SAFETY: o gancho só roda dentro de `trocar`, enquanto `c` está vivo e só é lido
            let c: &Cen = unsafe { &*(c2 as *const Cen) };
            if agora - inicio == 10_000 {
                let lista = listar(&c.ctx());
                let outro = c.trocar_outro();
                let mut v = visto2.lock().unwrap();
                v.push((c.estado_de(GUID), lista.em_andamento, outro));
                drop(v);
                manter(&c.ctx(), GUID).unwrap();
            }
        }));
        c.trocar(GUID, "cloudflare").unwrap();
        let visto = visto.lock().unwrap();
        let (estado, em_andamento, outro) = &visto[0];
        assert!(matches!(estado, EstadoAdaptador::Contando { servidor: "Cloudflare", lido_confirma: true, restante_s: 50, volta_para } if volta_para == "manual 192.168.0.1"), "{estado:?}");
        assert_eq!(em_andamento.as_deref(), Some(GUID));
        assert!(outro.as_ref().unwrap_err().contains("em andamento"), "um adaptador por vez: {outro:?}");
        assert_eq!(c.dns.config_de(GUID), Servidor::Cloudflare.config());
        assert_eq!(c.registro(), EstadoRegistro::Aplicado);
        assert_eq!(c.estado_de(GUID), EstadoAdaptador::Mantido { anterior: "manual 192.168.0.1".into() });
    }

    impl Cen {
        fn trocar_outro(&self) -> Result<Sessao, String> {
            iniciar_aplicar(&self.ctx(), OUTRO, "google")
        }
    }

    #[test]
    fn voltar_agora_devolve_o_manual_anterior() {
        let c = Cen::novo(manual(), Modo::Aprovado);
        let c2 = &c as *const Cen as usize;
        let inicio = *c.tempo.ms.lock().unwrap();
        *c.tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
            let c: &Cen = unsafe { &*(c2 as *const Cen) };
            if agora - inicio == 5_000 {
                voltar_agora(&c.ctx(), GUID).unwrap();
            }
        }));
        c.trocar(GUID, "google").unwrap();
        assert_eq!(c.dns.config_de(GUID), manual());
        assert_eq!(c.estado_de(GUID), EstadoAdaptador::VoltouSozinho { motivo: Motivo::VoltarAgora, anterior: "manual 192.168.0.1".into() });
    }

    #[test]
    fn uac_negado_nada_muda_e_a_tela_diz_isso() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Negado);
        c.trocar(GUID, "google").unwrap();
        assert_eq!(c.dns.config_de(GUID), ConfigDns::Automatico);
        assert_eq!(c.estado_de(GUID), EstadoAdaptador::Negado { atual: "Automático (DHCP)".into() });
        assert_eq!(c.registro(), EstadoRegistro::Desfeito, "registro virou falhou: sem Desfazer");
        assert!(!registro::ultimo_desfazivel_de(&travar(&c.db), TipoRegistro::Dns, GUID).unwrap().is_some());
        // "Tentar de novo" dispensa a mensagem e deixa pedir outra vez
        dispensar(&c.ctx(), GUID).unwrap();
        assert_eq!(c.estado_de(GUID), EstadoAdaptador::Livre);
    }

    #[test]
    fn leitura_que_nao_confirma_nao_diz_aplicado() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::NaoConfirma);
        c.trocar(GUID, "cloudflare").unwrap();
        let EstadoAdaptador::NaoConfirmou { esperado, lido, termo } = c.estado_de(GUID) else { panic!("esperava NaoConfirmou") };
        assert_eq!(esperado, "Cloudflare 1.1.1.1 · 1.0.0.1");
        assert_eq!(lido, "Automático (DHCP)");
        assert!(termo.starts_with("Get-DnsClientServerAddress"));
        assert!(!c.registro().desfazivel());
    }

    #[test]
    fn app_fechado_na_contagem_fica_pendente_so_com_desfazer_e_depois_voltou_sozinho() {
        let c = Cen::novo(manual(), Modo::Aprovado);
        // A troca começou e o app fechou: o registro ficou Pendente e o DNS está no valor novo
        let s = iniciar_aplicar(&c.ctx(), GUID, "cloudflare").unwrap();
        c.dns.mudar(GUID, Servidor::Cloudflare.config());
        drop(s);
        let reaberto = EstadoDns::default();
        let ctx = Contexto { estado: &reaberto, ..c.ctx() };
        let a = listar(&ctx);
        assert_eq!(a.pendentes, 1);
        assert_eq!(a.adaptadores[0].estado, EstadoAdaptador::Pendente { anterior: "manual 192.168.0.1".into() });
        // Não troca de novo por cima do pendente
        assert!(iniciar_aplicar(&ctx, GUID, "google").unwrap_err().contains("pendente"));
        // O processo elevado devolve o valor: "voltou sozinho", não "Pendente"
        c.dns.mudar(GUID, manual());
        let a = listar(&ctx);
        assert_eq!(a.pendentes, 0);
        assert_eq!(a.adaptadores[0].estado, EstadoAdaptador::VoltouSozinho { motivo: Motivo::Reaberto, anterior: "manual 192.168.0.1".into() });
        dispensar(&ctx, GUID).unwrap();
        assert_eq!(listar(&ctx).adaptadores[0].estado, EstadoAdaptador::Livre);
    }

    #[test]
    fn desfazer_do_pendente_restaura_com_administrador() {
        let c = Cen::novo(manual(), Modo::Aprovado);
        iniciar_aplicar(&c.ctx(), GUID, "google").unwrap();
        c.dns.mudar(GUID, Servidor::Google.config());
        let reaberto = EstadoDns::default();
        let ctx = Contexto { estado: &reaberto, ..c.ctx() };
        let s = iniciar_desfazer(&ctx, GUID).unwrap();
        acompanhar(&ctx, &s);
        assert_eq!(c.dns.config_de(GUID), manual());
        assert_eq!(listar(&ctx).adaptadores[0].estado, EstadoAdaptador::Desfeito { anterior: "manual 192.168.0.1".into() });
        assert!(registro::ultimo_desfazivel_de(&travar(&c.db), TipoRegistro::Dns, GUID).unwrap().is_none());
        // Sem registro desfazível, não há o que desfazer
        assert!(iniciar_desfazer(&ctx, GUID).is_err());
    }

    #[test]
    fn desfazer_negado_mantem_o_registro() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        let inicio = *c.tempo.ms.lock().unwrap();
        let c2 = &c as *const Cen as usize;
        *c.tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
            let c: &Cen = unsafe { &*(c2 as *const Cen) };
            if agora - inicio == 1_000 {
                manter(&c.ctx(), GUID).unwrap();
            }
        }));
        c.trocar(GUID, "cloudflare").unwrap();
        *c.el.modo.lock().unwrap() = Modo::Negado;
        let ctx = c.ctx();
        let s = iniciar_desfazer(&ctx, GUID).unwrap();
        acompanhar(&ctx, &s);
        assert_eq!(c.dns.config_de(GUID), Servidor::Cloudflare.config());
        assert!(matches!(c.estado_de(GUID), EstadoAdaptador::Negado { .. }));
        assert_eq!(c.registro(), EstadoRegistro::Aplicado);
    }

    #[test]
    fn so_aceita_servidor_da_lista_adaptador_do_formato_e_windows() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        for ruim in ["quad9", "1.1.1.1", "", "Cloudflare", "cloudflare; calc"] {
            assert!(iniciar_aplicar(&c.ctx(), GUID, ruim).is_err(), "{ruim:?}");
        }
        for ruim in ["", "{x}", "99999999-9999-9999-9999-999999999999", "../x"] {
            assert!(iniciar_aplicar(&c.ctx(), ruim, "google").is_err(), "{ruim:?}");
        }
        assert!(iniciar_aplicar(&c.ctx(), GUID, "automatico").unwrap_err().contains("já usa"));
        assert!(c.el.pedidos.lock().unwrap().is_empty());
        let mac = Contexto { so: So::MacOs, ..c.ctx() };
        assert!(iniciar_aplicar(&mac, GUID, "google").is_err());
        let l = listar(&mac);
        assert!(!l.disponivel);
        assert_eq!(l.motivo, Some("Só no Windows."));
        assert!(l.adaptadores.is_empty());
    }

    #[test]
    fn adaptador_com_valor_que_nao_cabe_fica_sem_troca() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        c.dns.adaptadores.lock().unwrap()[0].atual = Err("IPv6".into());
        let a = &listar(&c.ctx()).adaptadores[0];
        assert!(a.atual.is_none() && a.bloqueio.is_some());
        assert!(iniciar_aplicar(&c.ctx(), GUID, "google").is_err());
        assert!(c.dns.escritas.lock().unwrap().is_empty());
    }

    #[test]
    fn falha_de_leitura_vira_erro_com_termo_e_nada_alterado() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        *c.dns.leitura_falha.lock().unwrap() = Some("acesso negado".into());
        let l = listar(&c.ctx());
        assert!(l.disponivel && l.adaptadores.is_empty());
        assert_eq!(l.erro.unwrap().termo, "Get-DnsClientServerAddress · acesso negado");
    }

    #[test]
    fn lista_mostra_os_tres_servidores_com_enderecos_do_backend() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        let l = listar(&c.ctx());
        let nomes: Vec<_> = l.servidores.iter().map(|s| (s.nome, s.enderecos.join(" "))).collect();
        assert_eq!(nomes, vec![("Automático", "".to_string()), ("Cloudflare", "1.1.1.1 1.0.0.1".into()), ("Google", "8.8.8.8 8.8.4.4".into())]);
        assert_eq!(l.segundos_contagem, 60);
        // O DNS manual de outra origem não marca nenhuma opção
        assert_eq!(l.adaptadores[1].atual.as_ref().unwrap().servidor, None);
    }

    #[test]
    fn manter_e_voltar_fora_da_contagem_sao_recusados() {
        let c = Cen::novo(ConfigDns::Automatico, Modo::Aprovado);
        assert!(manter(&c.ctx(), GUID).is_err());
        assert!(voltar_agora(&c.ctx(), GUID).is_err());
        let s = iniciar_aplicar(&c.ctx(), GUID, "google").unwrap();
        // UAC ainda aberto: a contagem não começou
        assert!(manter(&c.ctx(), GUID).is_err());
        assert!(matches!(c.estado_de(GUID), EstadoAdaptador::AguardandoPermissao { acao: "aplicar", servidor: Some("Google") }));
        assert!(c.canal.sinal(&s.id).is_none());
        let _ = Sinal::Manter;
    }
}
