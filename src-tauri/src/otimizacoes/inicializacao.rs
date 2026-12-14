//! Apps de inicialização (RN24a.2): listar, desligar e ligar sem apagar o programa, aplicar em
//! lote com o valor anterior guardado e contar antes e depois. Windows: chaves Run do usuário;
//! macOS: só LaunchAgents do usuário (sem permissão de Automação, D-044).

use super::registro::{self, EstadoRegistro, Registro, TipoRegistro, travar};
use crate::historico::db::Db;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInicio {
    /// Identifica o app na lista que o backend gerou; é o que a tela devolve ao aplicar
    pub id: String,
    pub nome: String,
    pub comando: String,
    /// Texto para a tela ("Registro do usuário", "LaunchAgents do usuário")
    pub origem: String,
    pub ativo: bool,
}

pub trait Inicializacao: Send + Sync {
    fn listar(&self) -> Result<Vec<AppInicio>, String>;
    /// Liga ou desliga sem apagar o programa. O item continua guardado pelo sistema
    fn definir(&self, id: &str, ativo: bool) -> Result<(), String>;
}

#[derive(Debug, Clone, Serialize)]
pub struct ListaInicializacao {
    pub apps: Vec<AppInicio>,
    /// Quantos iniciam com o sistema agora: o único ganho prometido (RN24a.3)
    pub ativos: u32,
}

pub fn listar(ini: &dyn Inicializacao) -> Result<ListaInicializacao, String> {
    let mut apps = ini.listar()?;
    apps.sort_by_key(|a| a.nome.to_lowercase());
    let ativos = contar(&apps);
    Ok(ListaInicializacao { apps, ativos })
}

fn contar(apps: &[AppInicio]) -> u32 {
    apps.iter().filter(|a| a.ativo).count() as u32
}

/// Uma mudança pedida: `ligar = false` desliga o app
#[derive(Debug, Clone, Deserialize)]
pub struct Mudanca {
    pub id: String,
    pub ligar: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoMudanca {
    Aplicado,
    /// Já estava assim: nada foi tocado nem registrado
    JaNoEstado,
    Falhou,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemMudanca {
    pub id: String,
    pub nome: String,
    pub ligar: bool,
    pub estado: EstadoMudanca,
    pub registro_id: Option<i64>,
    pub motivo: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoInicializacao {
    pub lote_id: i64,
    pub itens: Vec<ItemMudanca>,
    /// Contagem medida antes e depois (`depois` é `None` se a releitura falhou)
    pub antes: u32,
    pub depois: Option<u32>,
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível gravar o registro: {e}")
}

/// Aplica o lote. Cada app só entra se estiver na lista que o sistema devolve agora (nunca confia
/// no que a tela mandou); o estado anterior vai para o registro ANTES de mudar o app. Uma falha não
/// impede as outras mudanças. `lote_id` vem de um perfil; sem ele cria o próprio lote.
pub fn aplicar(
    ini: &dyn Inicializacao,
    db: &Mutex<Db>,
    mudancas: &[Mudanca],
    lote_id: Option<i64>,
    agora: i64,
) -> Result<ResultadoInicializacao, String> {
    if mudancas.is_empty() {
        return Err("Nenhuma mudança escolhida.".into());
    }
    let atuais = ini.listar().map_err(|e| format!("Não foi possível ler os apps de inicialização: {e}"))?;
    let antes = contar(&atuais);
    // Valida tudo antes de mexer em qualquer app
    let mut escolhidas: Vec<(&AppInicio, bool)> = Vec::new();
    for m in mudancas {
        let app = atuais.iter().find(|a| a.id == m.id).ok_or("Um dos apps não está mais na lista. Verifique de novo.")?;
        if !escolhidas.iter().any(|(a, _)| a.id == app.id) {
            escolhidas.push((app, m.ligar));
        }
    }
    let lote_id = match lote_id {
        Some(id) => id,
        None => registro::novo_lote(&travar(db), agora, "inicializacao").map_err(erro_db)?,
    };
    let mut itens = Vec::new();
    for (app, ligar) in escolhidas {
        let mut item = ItemMudanca {
            id: app.id.clone(),
            nome: app.nome.clone(),
            ligar,
            estado: EstadoMudanca::JaNoEstado,
            registro_id: None,
            motivo: None,
        };
        if app.ativo != ligar {
            let anterior = serde_json::to_string(&app.ativo).map_err(|e| e.to_string())?;
            let id = registro::gravar(&travar(db), agora, Some(lote_id), TipoRegistro::Inicializacao, &app.id, &anterior)
                .map_err(erro_db)?;
            match ini.definir(&app.id, ligar) {
                Ok(()) => {
                    registro::marcar(&travar(db), id, EstadoRegistro::Aplicado).map_err(erro_db)?;
                    item.estado = EstadoMudanca::Aplicado;
                    item.registro_id = Some(id);
                }
                Err(e) => {
                    let _ = registro::marcar(&travar(db), id, EstadoRegistro::Falhou);
                    item.estado = EstadoMudanca::Falhou;
                    item.motivo = Some(e);
                }
            }
        }
        itens.push(item);
    }
    let depois = ini.listar().ok().map(|l| contar(&l));
    registro::gravar_contador(&travar(db), lote_id, Some(antes), depois).map_err(erro_db)?;
    Ok(ResultadoInicializacao { lote_id, itens, antes, depois })
}

/// Desfazer: devolve o app ao estado guardado (`true` = iniciava)
pub fn restaurar(ini: &dyn Inicializacao, registro: &Registro) -> Result<(), String> {
    let ativo: bool =
        serde_json::from_str(&registro.anterior).map_err(|_| "O estado anterior guardado está ilegível.".to_string())?;
    ini.definir(&registro.alvo, ativo)
}

#[cfg(test)]
pub mod teste {
    use super::*;

    #[derive(Default)]
    pub struct InicializacaoFalsa {
        pub apps: Mutex<Vec<AppInicio>>,
        pub falhar: Mutex<Vec<String>>,
        pub chamadas: Mutex<Vec<(String, bool)>>,
    }

    pub fn app(id: &str, ativo: bool) -> AppInicio {
        AppInicio { id: id.into(), nome: id.into(), comando: format!("{id}.exe"), origem: "Registro do usuário".into(), ativo }
    }

    impl InicializacaoFalsa {
        pub fn com(apps: &[(&str, bool)]) -> Self {
            let f = InicializacaoFalsa::default();
            *f.apps.lock().unwrap() = apps.iter().map(|(i, a)| app(i, *a)).collect();
            f
        }
        pub fn ativo(&self, id: &str) -> Option<bool> {
            self.apps.lock().unwrap().iter().find(|a| a.id == id).map(|a| a.ativo)
        }
    }

    impl Inicializacao for InicializacaoFalsa {
        fn listar(&self) -> Result<Vec<AppInicio>, String> {
            Ok(self.apps.lock().unwrap().clone())
        }
        fn definir(&self, id: &str, ativo: bool) -> Result<(), String> {
            self.chamadas.lock().unwrap().push((id.to_string(), ativo));
            if self.falhar.lock().unwrap().iter().any(|f| f == id) {
                return Err("acesso negado".into());
            }
            let mut apps = self.apps.lock().unwrap();
            let a = apps.iter_mut().find(|a| a.id == id).ok_or("não encontrado")?;
            a.ativo = ativo;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ajustes::teste::db;
    use super::teste::*;
    use super::*;

    fn m(id: &str, ligar: bool) -> Mudanca {
        Mudanca { id: id.into(), ligar }
    }

    #[test]
    fn lista_ordenada_com_contagem_dos_ativos() {
        let f = InicializacaoFalsa::com(&[("Zoom", true), ("alfa", false), ("Beta", true)]);
        let l = listar(&f).unwrap();
        assert_eq!(l.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["alfa", "Beta", "Zoom"]);
        assert_eq!(l.ativos, 2);
    }

    #[test]
    fn lote_desliga_guarda_o_anterior_e_conta_antes_e_depois() {
        let f = InicializacaoFalsa::com(&[("A", true), ("B", true), ("C", true), ("D", false)]);
        let db = db();
        let r = aplicar(&f, &db, &[m("A", false), m("B", false), m("C", false)], None, 100).unwrap();
        assert_eq!((r.antes, r.depois), (3, Some(0)));
        assert!(r.itens.iter().all(|i| i.estado == EstadoMudanca::Aplicado));
        let regs = registro::do_lote(&travar(&db), r.lote_id).unwrap();
        assert_eq!(regs.len(), 3);
        assert!(regs.iter().all(|x| x.anterior == "true" && x.estado == EstadoRegistro::Aplicado));
        let h = registro::historico(&travar(&db), 100).unwrap();
        assert_eq!((h[0].apps_antes, h[0].apps_depois), (Some(3), Some(0)));
    }

    #[test]
    fn app_que_nao_esta_na_lista_recusa_o_lote_inteiro_sem_mexer_em_nada() {
        let f = InicializacaoFalsa::com(&[("A", true)]);
        let db = db();
        let e = aplicar(&f, &db, &[m("A", false), m("../../etc/passwd", false)], None, 1).unwrap_err();
        assert!(e.contains("não está mais na lista"));
        assert!(f.chamadas.lock().unwrap().is_empty());
        assert_eq!(f.ativo("A"), Some(true));
        assert!(aplicar(&f, &db, &[], None, 1).is_err());
    }

    #[test]
    fn falha_num_app_nao_impede_os_outros_e_nao_oferece_desfazer() {
        let f = InicializacaoFalsa::com(&[("A", true), ("B", true)]);
        f.falhar.lock().unwrap().push("A".into());
        let db = db();
        let r = aplicar(&f, &db, &[m("A", false), m("B", false)], None, 1).unwrap();
        assert_eq!(r.itens[0].estado, EstadoMudanca::Falhou);
        assert_eq!(r.itens[0].motivo.as_deref(), Some("acesso negado"));
        assert_eq!(r.itens[1].estado, EstadoMudanca::Aplicado);
        assert_eq!((r.antes, r.depois), (2, Some(1)));
        let regs = registro::do_lote(&travar(&db), r.lote_id).unwrap();
        assert_eq!(regs[0].estado, EstadoRegistro::Falhou);
    }

    #[test]
    fn app_ja_no_estado_pedido_nao_e_tocado_nem_registrado() {
        let f = InicializacaoFalsa::com(&[("A", false)]);
        let db = db();
        let r = aplicar(&f, &db, &[m("A", false), m("A", true)], None, 1).unwrap();
        assert_eq!(r.itens.len(), 1, "id repetido vale só a primeira mudança");
        assert_eq!(r.itens[0].estado, EstadoMudanca::JaNoEstado);
        assert!(f.chamadas.lock().unwrap().is_empty());
        assert!(registro::do_lote(&travar(&db), r.lote_id).unwrap().is_empty());
    }

    #[test]
    fn restaurar_liga_de_volta_o_que_estava_ativo() {
        let f = InicializacaoFalsa::com(&[("A", true)]);
        let db = db();
        let r = aplicar(&f, &db, &[m("A", false)], None, 1).unwrap();
        assert_eq!(f.ativo("A"), Some(false));
        let reg = registro::buscar(&travar(&db), r.itens[0].registro_id.unwrap()).unwrap().unwrap();
        restaurar(&f, &reg).unwrap();
        assert_eq!(f.ativo("A"), Some(true));
    }

    #[test]
    fn ligar_um_app_desligado_guarda_falso_como_anterior() {
        let f = InicializacaoFalsa::com(&[("A", false)]);
        let db = db();
        let r = aplicar(&f, &db, &[m("A", true)], None, 1).unwrap();
        let reg = registro::buscar(&travar(&db), r.itens[0].registro_id.unwrap()).unwrap().unwrap();
        assert_eq!(reg.anterior, "false");
        restaurar(&f, &reg).unwrap();
        assert_eq!(f.ativo("A"), Some(false));
    }

    #[test]
    fn restaurar_recusa_estado_ilegivel() {
        let f = InicializacaoFalsa::com(&[("A", true)]);
        let reg = Registro {
            id: 1,
            lote_id: None,
            criado_em: 0,
            tipo: TipoRegistro::Inicializacao,
            alvo: "A".into(),
            anterior: "talvez".into(),
            estado: EstadoRegistro::Aplicado,
        };
        assert!(restaurar(&f, &reg).is_err());
        assert!(f.chamadas.lock().unwrap().is_empty());
    }
}
