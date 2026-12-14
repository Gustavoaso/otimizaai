//! Perfis (RN24a.8): Jogo, Dia a dia e Privacidade. Um perfil é só uma lista fechada de itens; nada
//! roda sem a tela mandar a lista que o usuário confirmou, e nenhum perfil inclui Liberar RAM
//! (o tipo `ItemPerfil` nem tem essa opção).

use super::ajustes;
use super::desfazer::Contexto;
use super::inicializacao::{self, EstadoMudanca, Mudanca, ResultadoInicializacao};
use super::registro::{self, travar};
use super::tipos::{Ajuste, So};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerfilId {
    Jogo,
    DiaADia,
    Privacidade,
}

impl PerfilId {
    fn texto(self) -> &'static str {
        match self {
            PerfilId::Jogo => "jogo",
            PerfilId::DiaADia => "dia_a_dia",
            PerfilId::Privacidade => "privacidade",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ItemPerfil {
    Ajuste { ajuste: Ajuste },
    /// Entra no perfil sem nenhum app marcado: quem escolhe os apps é o usuário (RN24a.2)
    Inicializacao,
}

#[derive(Debug, Clone, Serialize)]
pub struct Perfil {
    pub id: PerfilId,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub itens: Vec<ItemPerfil>,
    /// Perfil sem itens neste sistema (Privacidade no Mac): a tela explica e leva a outro perfil
    pub vazio: bool,
}

fn aj(ajuste: Ajuste) -> ItemPerfil {
    ItemPerfil::Ajuste { ajuste }
}

// PREMISSA: composição dos perfis conforme RN24a.8 (premissa aprovada em D-044)
pub fn perfil(id: PerfilId, so: So) -> Perfil {
    let (titulo, descricao) = match id {
        PerfilId::Jogo => ("Jogo", "Menos coisas rodando em segundo plano enquanto você joga."),
        PerfilId::DiaADia => ("Dia a dia", "Sistema leve para trabalho e estudo."),
        PerfilId::Privacidade => ("Privacidade", "Menos coleta e menos propaganda no sistema. Não muda desempenho."),
    };
    let itens = match (id, so) {
        (PerfilId::Jogo, So::Windows) => vec![aj(Ajuste::GameDvr), ItemPerfil::Inicializacao],
        (PerfilId::Jogo, So::MacOs) => {
            vec![ItemPerfil::Inicializacao, aj(Ajuste::AnimacoesDock), aj(Ajuste::AnimacoesJanelas)]
        }
        (PerfilId::DiaADia, So::Windows) => vec![ItemPerfil::Inicializacao, aj(Ajuste::Dicas)],
        (PerfilId::DiaADia, So::MacOs) => {
            vec![ItemPerfil::Inicializacao, aj(Ajuste::AnimacoesDock), aj(Ajuste::AnimacoesJanelas)]
        }
        (PerfilId::Privacidade, So::Windows) => {
            vec![aj(Ajuste::IdPublicidade), aj(Ajuste::ExperienciasPersonalizadas), aj(Ajuste::Dicas)]
        }
        // Privacidade vazia no Mac; nenhum perfil em outros sistemas
        _ => vec![],
    };
    Perfil { id, titulo, descricao, vazio: itens.is_empty(), itens }
}

pub fn perfis(so: So) -> Vec<Perfil> {
    [PerfilId::Jogo, PerfilId::DiaADia, PerfilId::Privacidade].into_iter().map(|id| perfil(id, so)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoItemPerfil {
    Aplicado,
    JaAplicado,
    Falhou,
    /// Inicialização confirmada sem nenhum app marcado: nada a fazer
    SemApps,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoItemPerfil {
    pub item: ItemPerfil,
    pub estado: EstadoItemPerfil,
    pub motivo: Option<String>,
    pub registro_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoPerfil {
    pub lote_id: i64,
    pub itens: Vec<ResultadoItemPerfil>,
    pub inicializacao: Option<ResultadoInicializacao>,
}

/// Aplica só o que o usuário confirmou, e só se faz parte do perfil neste sistema. Tudo vai num
/// lote para "Desfazer o perfil". Uma falha não impede os outros itens.
pub fn aplicar(
    ctx: &Contexto,
    id: PerfilId,
    confirmados: &[ItemPerfil],
    apps: &[String],
    agora: i64,
) -> Result<ResultadoPerfil, String> {
    let p = perfil(id, ctx.so);
    if p.vazio {
        return Err("Este perfil não tem itens neste sistema.".into());
    }
    if confirmados.is_empty() {
        return Err("Nenhum item confirmado.".into());
    }
    let mut itens: Vec<ItemPerfil> = Vec::new();
    for c in confirmados {
        if !p.itens.contains(c) {
            return Err("Um dos itens não faz parte deste perfil.".into());
        }
        if !itens.contains(c) {
            itens.push(*c);
        }
    }
    let com_inicializacao = itens.contains(&ItemPerfil::Inicializacao);
    if !apps.is_empty() && !com_inicializacao {
        return Err("Há apps marcados, mas a inicialização não foi confirmada.".into());
    }
    // Confere os apps antes de mexer em qualquer ajuste: não aplica metade do perfil
    if !apps.is_empty() {
        let atuais = ctx.ini.listar().map_err(|e| format!("Não foi possível ler os apps de inicialização: {e}"))?;
        if apps.iter().any(|a| !atuais.iter().any(|x| &x.id == a)) {
            return Err("Um dos apps não está mais na lista. Verifique de novo.".into());
        }
    }
    let lote_id = registro::novo_lote(&travar(ctx.db), agora, &format!("perfil:{}", id.texto()))
        .map_err(|e| format!("Não foi possível gravar o registro: {e}"))?;
    let mut resultado = ResultadoPerfil { lote_id, itens: vec![], inicializacao: None };
    for item in itens {
        let r = match item {
            ItemPerfil::Ajuste { ajuste } => match ajustes::aplicar(ctx.sis, ctx.db, ctx.so, ajuste, Some(lote_id), agora) {
                Ok(r) => ResultadoItemPerfil {
                    item,
                    estado: if r.registro_id.is_some() { EstadoItemPerfil::Aplicado } else { EstadoItemPerfil::JaAplicado },
                    motivo: None,
                    registro_id: r.registro_id,
                },
                Err(e) => ResultadoItemPerfil { item, estado: EstadoItemPerfil::Falhou, motivo: Some(e), registro_id: None },
            },
            ItemPerfil::Inicializacao if apps.is_empty() => {
                ResultadoItemPerfil { item, estado: EstadoItemPerfil::SemApps, motivo: None, registro_id: None }
            }
            ItemPerfil::Inicializacao => {
                let mudancas: Vec<Mudanca> = apps.iter().map(|a| Mudanca { id: a.clone(), ligar: false }).collect();
                match inicializacao::aplicar(ctx.ini, ctx.db, &mudancas, Some(lote_id), agora) {
                    Ok(r) => {
                        let falhou = r.itens.iter().any(|i| i.estado == EstadoMudanca::Falhou);
                        resultado.inicializacao = Some(r);
                        ResultadoItemPerfil {
                            item,
                            estado: if falhou { EstadoItemPerfil::Falhou } else { EstadoItemPerfil::Aplicado },
                            motivo: falhou.then(|| "Algum app não pôde ser desligado.".to_string()),
                            registro_id: None,
                        }
                    }
                    Err(e) => ResultadoItemPerfil { item, estado: EstadoItemPerfil::Falhou, motivo: Some(e), registro_id: None },
                }
            }
        };
        resultado.itens.push(r);
    }
    Ok(resultado)
}


#[cfg(test)]
mod tests {
    use super::super::ajustes::teste::{SistemaFalso, db};
    use super::super::desfazer::desfazer_lote;
    use super::super::inicializacao::teste::InicializacaoFalsa;
    use super::*;
    use std::sync::Mutex;

    fn ctx<'a>(s: &'a SistemaFalso, i: &'a InicializacaoFalsa, d: &'a Mutex<crate::historico::db::Db>, so: So) -> Contexto<'a> {
        Contexto { sis: s, ini: i, db: d, so }
    }

    fn nomes(p: &Perfil) -> Vec<String> {
        p.itens.iter().map(|i| serde_json::to_string(i).unwrap()).collect()
    }

    #[test]
    fn composicao_dos_perfis_por_so() {
        let jogo = perfil(PerfilId::Jogo, So::Windows);
        assert_eq!(jogo.itens, vec![aj(Ajuste::GameDvr), ItemPerfil::Inicializacao]);
        let dia = perfil(PerfilId::DiaADia, So::Windows);
        assert_eq!(dia.itens, vec![ItemPerfil::Inicializacao, aj(Ajuste::Dicas)]);
        let priv_win = perfil(PerfilId::Privacidade, So::Windows);
        assert_eq!(priv_win.itens.len(), 3);
        let jogo_mac = perfil(PerfilId::Jogo, So::MacOs);
        assert!(jogo_mac.itens.contains(&ItemPerfil::Inicializacao) && jogo_mac.itens.contains(&aj(Ajuste::AnimacoesDock)));
        assert_eq!(perfil(PerfilId::DiaADia, So::MacOs).itens.len(), 3);
    }

    #[test]
    fn privacidade_e_vazia_no_mac_e_tudo_e_vazio_em_outro_so() {
        assert!(perfil(PerfilId::Privacidade, So::MacOs).vazio);
        assert!(!perfil(PerfilId::Privacidade, So::Windows).vazio);
        assert!(perfis(So::Outro).iter().all(|p| p.vazio));
    }

    #[test]
    fn todo_item_de_perfil_existe_no_so_do_perfil() {
        for so in [So::Windows, So::MacOs] {
            for p in perfis(so) {
                for item in p.itens {
                    if let ItemPerfil::Ajuste { ajuste } = item {
                        assert!(ajustes::definicao(ajuste, so).is_some(), "{ajuste:?} em {so:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn item_serializa_para_a_tela() {
        assert_eq!(serde_json::to_string(&ItemPerfil::Inicializacao).unwrap(), "{\"tipo\":\"inicializacao\"}");
        assert_eq!(serde_json::to_string(&aj(Ajuste::GameDvr)).unwrap(), "{\"tipo\":\"ajuste\",\"ajuste\":\"game_dvr\"}");
        assert_eq!(nomes(&perfil(PerfilId::Privacidade, So::MacOs)).len(), 0);
        let volta: ItemPerfil = serde_json::from_str("{\"tipo\":\"ajuste\",\"ajuste\":\"dicas\"}").unwrap();
        assert_eq!(volta, aj(Ajuste::Dicas));
        assert!(serde_json::from_str::<ItemPerfil>("{\"tipo\":\"liberar_ram\"}").is_err());
    }

    #[test]
    fn aplica_so_o_que_foi_confirmado() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true)]), db());
        let r = aplicar(&ctx(&s, &i, &d, So::Windows), PerfilId::Jogo, &[aj(Ajuste::GameDvr)], &[], 1).unwrap();
        assert_eq!(r.itens.len(), 1);
        assert_eq!(r.itens[0].estado, EstadoItemPerfil::Aplicado);
        assert_eq!(i.ativo("A"), Some(true), "inicialização não foi confirmada: nada mexeu");
        assert!(r.inicializacao.is_none());
    }

    #[test]
    fn recusa_item_fora_do_perfil_lista_vazia_e_perfil_vazio_sem_tocar_em_nada() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true)]), db());
        let c = ctx(&s, &i, &d, So::Windows);
        assert!(aplicar(&c, PerfilId::Jogo, &[aj(Ajuste::GameDvr), aj(Ajuste::IdPublicidade)], &[], 1).is_err());
        assert!(aplicar(&c, PerfilId::Jogo, &[], &[], 1).is_err());
        assert!(aplicar(&c, PerfilId::Jogo, &[aj(Ajuste::GameDvr)], &["A".into()], 1).is_err(), "apps sem confirmar a inicialização");
        assert!(aplicar(&c, PerfilId::Jogo, &[aj(Ajuste::GameDvr), ItemPerfil::Inicializacao], &["fantasma".into()], 1).is_err());
        let mac = ctx(&s, &i, &d, So::MacOs);
        assert!(aplicar(&mac, PerfilId::Privacidade, &[aj(Ajuste::IdPublicidade)], &[], 1).is_err());
        assert!(s.escritas.lock().unwrap().is_empty());
        assert!(i.chamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn inicializacao_confirmada_sem_apps_nao_faz_nada() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true)]), db());
        let r = aplicar(&ctx(&s, &i, &d, So::Windows), PerfilId::DiaADia, &[ItemPerfil::Inicializacao], &[], 1).unwrap();
        assert_eq!(r.itens[0].estado, EstadoItemPerfil::SemApps);
        assert!(i.chamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn perfil_inteiro_com_apps_vai_num_lote_e_desfaz_de_uma_vez() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::com(&[("A", true), ("B", true), ("C", true)]), db());
        let c = ctx(&s, &i, &d, So::Windows);
        let r = aplicar(&c, PerfilId::DiaADia, &[ItemPerfil::Inicializacao, aj(Ajuste::Dicas)], &["A".into(), "B".into()], 5).unwrap();
        assert!(r.itens.iter().all(|x| x.estado == EstadoItemPerfil::Aplicado));
        let ini = r.inicializacao.unwrap();
        assert_eq!((ini.antes, ini.depois), (3, Some(1)));
        assert_eq!(registro::do_lote(&travar(&d), r.lote_id).unwrap().len(), 3);
        let h = registro::historico(&travar(&d), 5).unwrap();
        assert_eq!(h[0].origem, "perfil:dia_a_dia");
        assert_eq!(desfazer_lote(&c, r.lote_id).unwrap().desfeitos, 3);
        assert_eq!(i.ativo("A"), Some(true));
        assert!(s.valores.lock().unwrap().is_empty());
    }

    #[test]
    fn falha_num_ajuste_nao_impede_os_outros_itens() {
        let (s, i, d) = (SistemaFalso::default(), InicializacaoFalsa::default(), db());
        *s.falhar_na_escrita.lock().unwrap() = Some(0);
        let c = ctx(&s, &i, &d, So::Windows);
        let r = aplicar(&c, PerfilId::Privacidade, &[aj(Ajuste::IdPublicidade), aj(Ajuste::ExperienciasPersonalizadas)], &[], 1).unwrap();
        assert_eq!(r.itens[0].estado, EstadoItemPerfil::Falhou);
        assert!(r.itens[0].motivo.is_some());
        assert_eq!(r.itens[1].estado, EstadoItemPerfil::Aplicado);
    }
}
