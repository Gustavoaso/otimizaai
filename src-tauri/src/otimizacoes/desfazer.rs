//! Desfazer (RN20): um registro ou o lote inteiro ("Desfazer os 3"). Restaura o valor anterior
//! guardado ANTES da aplicação; nunca recebe valor da tela, só o id do registro ou do lote.

use super::ajustes::{self, Sistema};
use super::inicializacao::{self, Inicializacao};
use super::registro::{self, EstadoRegistro, Registro, TipoRegistro, travar};
use super::tipos::So;
use crate::historico::db::Db;
use serde::Serialize;
use std::sync::Mutex;

pub struct Contexto<'a> {
    pub sis: &'a dyn Sistema,
    pub ini: &'a dyn Inicializacao,
    pub db: &'a Mutex<Db>,
    pub so: So,
}

#[derive(Debug, Clone, Serialize)]
pub struct Falha {
    pub alvo: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoDesfazer {
    pub desfeitos: u32,
    pub falhas: Vec<Falha>,
    /// Contagem de apps de inicialização depois de desfazer (só se o desfazer mexeu em apps)
    pub apps_ativos: Option<u32>,
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível gravar o registro: {e}")
}

fn restaurar(ctx: &Contexto, r: &Registro) -> Result<(), String> {
    match r.tipo {
        TipoRegistro::Ajuste => ajustes::restaurar(ctx.sis, ctx.so, r),
        TipoRegistro::Inicializacao => inicializacao::restaurar(ctx.ini, r),
        // Escreve em HKLM: só o Desfazer do Avançado, que pede administrador (RN24b.4)
        TipoRegistro::Avancado | TipoRegistro::Dns => Err("Este item é da seção Avançado: desfaça por lá (pede administrador).".into()),
        TipoRegistro::ModoMinimo => Err("Este item é do Modo mínimo: desfaça por lá (pede administrador).".into()),
    }
}

fn desfazer_um(ctx: &Contexto, r: &Registro, res: &mut ResultadoDesfazer) -> Result<(), String> {
    match restaurar(ctx, r) {
        Ok(()) => {
            registro::marcar(&travar(ctx.db), r.id, EstadoRegistro::Desfeito).map_err(erro_db)?;
            res.desfeitos += 1;
        }
        Err(motivo) => res.falhas.push(Falha { alvo: r.alvo.clone(), motivo }),
    }
    Ok(())
}

fn contar_apps(ctx: &Contexto, tocou_em_apps: bool) -> Option<u32> {
    if !tocou_em_apps {
        return None;
    }
    inicializacao::listar(ctx.ini).ok().map(|l| l.ativos)
}

pub fn desfazer_registro(ctx: &Contexto, id: i64) -> Result<ResultadoDesfazer, String> {
    let r = registro::buscar(&travar(ctx.db), id)
        .map_err(erro_db)?
        .ok_or("Esse registro não existe mais (o app guarda por 30 dias).")?;
    match r.estado {
        EstadoRegistro::Desfeito => return Err("Isso já foi desfeito.".into()),
        EstadoRegistro::Falhou => return Err("Isso não chegou a ser aplicado, então não há o que desfazer.".into()),
        _ => {}
    }
    let mut res = ResultadoDesfazer { desfeitos: 0, falhas: vec![], apps_ativos: None };
    desfazer_um(ctx, &r, &mut res)?;
    res.apps_ativos = contar_apps(ctx, r.tipo == TipoRegistro::Inicializacao);
    Ok(res)
}

/// Do último para o primeiro. Falha em um item não impede os outros; o que sobrar fica desfazível
pub fn desfazer_lote(ctx: &Contexto, lote_id: i64) -> Result<ResultadoDesfazer, String> {
    let itens = registro::do_lote(&travar(ctx.db), lote_id).map_err(erro_db)?;
    let pendentes: Vec<&Registro> = itens.iter().rev().filter(|r| r.estado.desfazivel()).collect();
    if pendentes.is_empty() {
        return Err("Não há nada para desfazer neste grupo.".into());
    }
    let mut res = ResultadoDesfazer { desfeitos: 0, falhas: vec![], apps_ativos: None };
    for r in &pendentes {
        desfazer_um(ctx, r, &mut res)?;
    }
    res.apps_ativos = contar_apps(ctx, pendentes.iter().any(|r| r.tipo == TipoRegistro::Inicializacao));
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::super::ajustes::teste::{SistemaFalso, db};
    use super::super::inicializacao::teste::InicializacaoFalsa;
    use super::super::inicializacao::{Mudanca, aplicar as aplicar_apps};
    use super::super::tipos::Ajuste;
    use super::*;

    fn ctx<'a>(s: &'a SistemaFalso, i: &'a InicializacaoFalsa, d: &'a Mutex<Db>) -> Contexto<'a> {
        Contexto { sis: s, ini: i, db: d, so: So::Windows }
    }

    fn desligar(ids: &[&str]) -> Vec<Mudanca> {
        ids.iter().map(|i| Mudanca { id: i.to_string(), ligar: false }).collect()
    }

    #[test]
    fn desfazer_ajuste_restaura_e_nao_repete() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::default(), db());
        let r = ajustes::aplicar(&s, &d, So::Windows, Ajuste::IdPublicidade, None, 1).unwrap();
        let res = desfazer_registro(&ctx(&s, &i, &d), r.registro_id.unwrap()).unwrap();
        assert_eq!((res.desfeitos, res.falhas.len()), (1, 0));
        assert!(s.valores.lock().unwrap().is_empty(), "o ajuste não existia antes: voltou a não existir");
        assert!(desfazer_registro(&ctx(&s, &i, &d), r.registro_id.unwrap()).is_err());
    }

    #[test]
    fn registro_inexistente_ou_que_falhou_nao_desfaz() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::default(), db());
        assert!(desfazer_registro(&ctx(&s, &i, &d), 999).is_err());
        let id = registro::gravar(&travar(&d), 1, None, TipoRegistro::Ajuste, "dicas", "[]").unwrap();
        registro::marcar(&travar(&d), id, EstadoRegistro::Falhou).unwrap();
        assert!(desfazer_registro(&ctx(&s, &i, &d), id).is_err());
        assert!(s.escritas.lock().unwrap().is_empty());
    }

    #[test]
    fn desfazer_os_3_restaura_o_lote_inteiro_e_recontar() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true), ("B", true), ("C", true), ("D", true)]), db());
        let r = aplicar_apps(&i, &d, &desligar(&["A", "B", "C"]), None, 1).unwrap();
        assert_eq!(r.depois, Some(1));
        let res = desfazer_lote(&ctx(&s, &i, &d), r.lote_id).unwrap();
        assert_eq!(res.desfeitos, 3);
        assert_eq!(res.apps_ativos, Some(4));
        assert!(["A", "B", "C", "D"].iter().all(|x| i.ativo(x) == Some(true)));
        assert!(desfazer_lote(&ctx(&s, &i, &d), r.lote_id).is_err(), "segunda vez: nada a desfazer");
    }

    #[test]
    fn desfazer_individual_deixa_o_resto_do_lote_desfazivel() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true), ("B", true)]), db());
        let r = aplicar_apps(&i, &d, &desligar(&["A", "B"]), None, 1).unwrap();
        let res = desfazer_registro(&ctx(&s, &i, &d), r.itens[0].registro_id.unwrap()).unwrap();
        assert_eq!(res.apps_ativos, Some(1));
        assert_eq!((i.ativo("A"), i.ativo("B")), (Some(true), Some(false)));
        let h = registro::historico(&travar(&d), 1).unwrap();
        assert!(h[0].pode_desfazer);
        assert_eq!(desfazer_lote(&ctx(&s, &i, &d), r.lote_id).unwrap().desfeitos, 1);
    }

    #[test]
    fn falha_em_um_item_do_lote_nao_impede_os_outros() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true), ("B", true)]), db());
        let r = aplicar_apps(&i, &d, &desligar(&["A", "B"]), None, 1).unwrap();
        i.falhar.lock().unwrap().push("B".into());
        let res = desfazer_lote(&ctx(&s, &i, &d), r.lote_id).unwrap();
        assert_eq!(res.desfeitos, 1);
        assert_eq!(res.falhas.len(), 1);
        assert_eq!(res.falhas[0].alvo, "B");
        // B continua desfazível
        i.falhar.lock().unwrap().clear();
        assert_eq!(desfazer_lote(&ctx(&s, &i, &d), r.lote_id).unwrap().desfeitos, 1);
    }

    #[test]
    fn lote_misto_de_ajuste_e_app_volta_tudo() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true)]), db());
        let lote = registro::novo_lote(&travar(&d), 1, "perfil:jogo").unwrap();
        ajustes::aplicar(&s, &d, So::Windows, Ajuste::GameDvr, Some(lote), 1).unwrap();
        aplicar_apps(&i, &d, &desligar(&["A"]), Some(lote), 1).unwrap();
        let res = desfazer_lote(&ctx(&s, &i, &d), lote).unwrap();
        assert_eq!(res.desfeitos, 2);
        assert!(s.valores.lock().unwrap().is_empty());
        assert_eq!(i.ativo("A"), Some(true));
    }
}
