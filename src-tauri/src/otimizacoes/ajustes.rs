//! Ajustes de configuração da RN24a.1: ler o valor atual, aplicar e desfazer. A regra (guardar o
//! valor anterior ANTES de aplicar, restaurar no Desfazer) é pura e roda sobre `Sistema`, que no
//! Windows é o registro do usuário e no macOS é o `defaults`; nos testes é uma versão falsa.
//! Nenhum ajuste pede administrador (todos em HKCU ou nas preferências do usuário).

use super::registro::{self, EstadoRegistro, Registro, TipoRegistro, travar};
use super::tipos::{Ajuste, Categoria, FonteGanho, Risco, So, Valor};
use crate::historico::db::Db;
use serde::Serialize;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Local {
    /// Valor DWORD em HKEY_CURRENT_USER (só Windows)
    Registro { caminho: &'static str, nome: &'static str },
    /// Preferência booleana lida e escrita por `defaults` (só macOS)
    Defaults { dominio: &'static str, chave: &'static str },
}

#[derive(Debug, Clone, Copy)]
pub struct Entrada {
    pub local: Local,
    /// Valor que o ajuste coloca
    pub otimizado: Valor,
}

#[derive(Debug)]
pub struct Definicao {
    pub ajuste: Ajuste,
    pub so: So,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub categoria: Categoria,
    pub entradas: &'static [Entrada],
}

/// Acesso ao sistema. `escrever(.., None)` apaga a configuração (ela não existia antes)
pub trait Sistema: Send + Sync {
    fn ler(&self, local: &Local) -> Result<Option<Valor>, String>;
    fn escrever(&self, local: &Local, valor: Option<Valor>) -> Result<(), String>;
}

const fn reg(caminho: &'static str, nome: &'static str) -> Entrada {
    Entrada { local: Local::Registro { caminho, nome }, otimizado: Valor::Numero(0) }
}

const fn pref(dominio: &'static str, chave: &'static str) -> Entrada {
    Entrada { local: Local::Defaults { dominio, chave }, otimizado: Valor::Booleano(false) }
}

const CONTEUDO: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";

// PREMISSA: caminhos e nomes do registro e das preferências do macOS abaixo vêm do conhecimento
// geral do sistema, não de documentação do projeto; conferir numa VM Windows 10/11 e num Mac
// antes de publicar. Confirmar com: dono
pub static DEFINICOES: [Definicao; 7] = [
    Definicao {
        ajuste: Ajuste::GameDvr,
        so: So::Windows,
        titulo: "Desligar gravação em segundo plano (Game DVR)",
        descricao: "Para a captura automática de vídeo que o Windows mantém ligada sem você pedir.",
        categoria: Categoria::Desempenho,
        entradas: &[reg("System\\GameConfigStore", "GameDVR_Enabled"), reg("Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled")],
    },
    Definicao {
        ajuste: Ajuste::Transparencia,
        so: So::Windows,
        titulo: "Desligar efeitos de transparência",
        descricao: "Troca o vidro das janelas por cor sólida.",
        categoria: Categoria::Desempenho,
        entradas: &[reg("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency")],
    },
    Definicao {
        ajuste: Ajuste::IdPublicidade,
        so: So::Windows,
        titulo: "ID de publicidade",
        descricao: "Impede que apps usem um identificador para personalizar anúncios.",
        categoria: Categoria::PrivacidadeConforto,
        entradas: &[reg("Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled")],
    },
    Definicao {
        ajuste: Ajuste::ExperienciasPersonalizadas,
        so: So::Windows,
        titulo: "Experiências personalizadas",
        descricao: "Para o uso dos seus dados de diagnóstico para sugerir dicas e anúncios personalizados.",
        categoria: Categoria::PrivacidadeConforto,
        entradas: &[reg("Software\\Microsoft\\Windows\\CurrentVersion\\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled")],
    },
    Definicao {
        ajuste: Ajuste::Dicas,
        so: So::Windows,
        titulo: "Dicas, sugestões e anúncios no menu Iniciar",
        descricao: "Remove recomendações e propagandas do sistema.",
        categoria: Categoria::PrivacidadeConforto,
        entradas: &[
            reg(CONTEUDO, "SystemPaneSuggestionsEnabled"),
            reg(CONTEUDO, "SubscribedContent-338388Enabled"),
            reg(CONTEUDO, "SubscribedContent-338389Enabled"),
            reg(CONTEUDO, "SoftLandingEnabled"),
        ],
    },
    Definicao {
        ajuste: Ajuste::AnimacoesDock,
        so: So::MacOs,
        titulo: "Reduzir animações do Dock",
        descricao: "Desliga a animação de abertura de apps no Dock. O Dock reinicia por um instante.",
        categoria: Categoria::Desempenho,
        entradas: &[pref("com.apple.dock", "launchanim")],
    },
    Definicao {
        ajuste: Ajuste::AnimacoesJanelas,
        so: So::MacOs,
        titulo: "Reduzir animações das janelas",
        descricao: "Desliga as animações de abrir e fechar janelas. Vale para apps abertos a partir de agora.",
        categoria: Categoria::Desempenho,
        entradas: &[pref("NSGlobalDomain", "NSAutomaticWindowAnimationsEnabled")],
    },
];

pub fn definicao(ajuste: Ajuste, so: So) -> Option<&'static Definicao> {
    DEFINICOES.iter().find(|d| d.ajuste == ajuste && d.so == so)
}

pub fn definicoes(so: So) -> impl Iterator<Item = &'static Definicao> {
    DEFINICOES.iter().filter(move |d| d.so == so)
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível gravar o registro: {e}")
}

fn ler_todas(sis: &dyn Sistema, def: &Definicao) -> Result<Vec<Option<Valor>>, String> {
    def.entradas.iter().map(|e| sis.ler(&e.local)).collect()
}

/// Aplicado = todas as entradas já têm o valor do ajuste; entrada ausente conta como não aplicado
fn esta_aplicado(def: &Definicao, atuais: &[Option<Valor>]) -> bool {
    def.entradas.iter().zip(atuais).all(|(e, atual)| *atual == Some(e.otimizado))
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemAjuste {
    pub ajuste: Ajuste,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub categoria: Categoria,
    pub risco: Risco,
    pub fonte_ganho: FonteGanho,
    /// Sempre falso na Onda 1; a Onda 3 muda isso
    pub exige_admin: bool,
    /// Estado lido agora do sistema (não do registro)
    pub aplicado: bool,
    /// Não deu para ler o valor atual: a tela mostra o motivo e não oferece aplicar
    pub erro_leitura: Option<String>,
    /// Registro a usar no Desfazer, quando este app aplicou e ainda dentro dos 30 dias
    pub registro_id: Option<i64>,
    pub aplicado_em: Option<i64>,
}

pub fn listar(sis: &dyn Sistema, db: &Mutex<Db>, so: So) -> Vec<ItemAjuste> {
    definicoes(so)
        .map(|def| {
            let (aplicado, erro_leitura) = match ler_todas(sis, def) {
                Ok(atuais) => (esta_aplicado(def, &atuais), None),
                Err(e) => (false, Some(e)),
            };
            // Só oferece Desfazer enquanto o ajuste continua aplicado
            let registro = if aplicado { registro::ultimo_desfazivel(&travar(db), def.ajuste.texto()).ok().flatten() } else { None };
            ItemAjuste {
                ajuste: def.ajuste,
                titulo: def.titulo,
                descricao: def.descricao,
                categoria: def.categoria,
                risco: Risco::Baixo,
                fonte_ganho: FonteGanho::SemProva,
                exige_admin: false,
                aplicado,
                erro_leitura,
                registro_id: registro.as_ref().map(|r| r.id),
                aplicado_em: registro.map(|r| r.criado_em),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoAplicacao {
    Aplicado,
    /// Já estava no valor do ajuste: nada foi tocado nem registrado
    JaAplicado,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoAjuste {
    pub ajuste: Ajuste,
    pub estado: EstadoAplicacao,
    pub registro_id: Option<i64>,
}

/// Lê o valor atual, grava-o no registro como `pendente` e só então escreve. Se a escrita falhar
/// no meio, devolve o que já escreveu e marca `falhou`; se a devolução também falhar, mantém `pendente`.
pub fn aplicar(
    sis: &dyn Sistema,
    db: &Mutex<Db>,
    so: So,
    ajuste: Ajuste,
    lote_id: Option<i64>,
    agora: i64,
) -> Result<ResultadoAjuste, String> {
    let def = definicao(ajuste, so).ok_or("Este ajuste não existe neste sistema.")?;
    let anteriores = ler_todas(sis, def).map_err(|e| format!("Não foi possível ler o valor atual: {e}"))?;
    if esta_aplicado(def, &anteriores) {
        return Ok(ResultadoAjuste { ajuste, estado: EstadoAplicacao::JaAplicado, registro_id: None });
    }
    let json = serde_json::to_string(&anteriores).map_err(|e| e.to_string())?;
    let id = registro::gravar(&travar(db), agora, lote_id, TipoRegistro::Ajuste, ajuste.texto(), &json).map_err(erro_db)?;
    for (i, entrada) in def.entradas.iter().enumerate() {
        if let Err(e) = sis.escrever(&entrada.local, Some(entrada.otimizado)) {
            // Devolve o que já mudou. Se alguma devolução falhar, o sistema ficou alterado: o registro
            // continua `pendente` (desfazível) para o Desfazer tentar de novo, e o erro diz a verdade.
            let mut devolucao_falhou = false;
            for (j, anterior) in anteriores.iter().enumerate().take(i) {
                if sis.escrever(&def.entradas[j].local, *anterior).is_err() {
                    devolucao_falhou = true;
                }
            }
            if devolucao_falhou {
                return Err(format!(
                    "Não foi possível aplicar: {e}. Também não foi possível devolver o que já tinha mudado: o sistema ficou alterado. Use o Desfazer para restaurar."
                ));
            }
            let _ = registro::marcar(&travar(db), id, EstadoRegistro::Falhou);
            return Err(format!("Não foi possível aplicar: {e}. Nada foi alterado."));
        }
    }
    registro::marcar(&travar(db), id, EstadoRegistro::Aplicado).map_err(erro_db)?;
    Ok(ResultadoAjuste { ajuste, estado: EstadoAplicacao::Aplicado, registro_id: Some(id) })
}

/// Escreve de volta o valor anterior guardado no registro (Desfazer)
pub fn restaurar(sis: &dyn Sistema, so: So, registro: &Registro) -> Result<(), String> {
    let ajuste = Ajuste::de_texto(&registro.alvo).ok_or("Ajuste desconhecido no registro.")?;
    let def = definicao(ajuste, so).ok_or("Este ajuste não existe neste sistema.")?;
    let anteriores: Vec<Option<Valor>> =
        serde_json::from_str(&registro.anterior).map_err(|_| "O valor anterior guardado está ilegível.".to_string())?;
    if anteriores.len() != def.entradas.len() {
        return Err("O valor anterior guardado não combina com este ajuste.".into());
    }
    // Tenta todas, para uma falha não deixar as outras sem restaurar
    let mut falhas = Vec::new();
    for (entrada, anterior) in def.entradas.iter().zip(anteriores) {
        if let Err(e) = sis.escrever(&entrada.local, anterior) {
            falhas.push(e);
        }
    }
    if falhas.is_empty() { Ok(()) } else { Err(falhas.join("; ")) }
}

#[cfg(test)]
pub mod teste {
    use super::*;
    use std::collections::HashMap;

    /// Sistema falso: guarda os valores na memória e registra as escritas
    #[derive(Default)]
    pub struct SistemaFalso {
        pub valores: Mutex<HashMap<Local, Valor>>,
        pub escritas: Mutex<Vec<(Local, Option<Valor>)>>,
        /// Falha a escrita de número N (a partir de 0), uma única vez
        pub falhar_na_escrita: Mutex<Option<usize>>,
        /// Falha toda escrita quando já houve N escritas com sucesso (simula devolução que também falha)
        pub falhar_sempre_apos: Mutex<Option<usize>>,
        pub falhar_leitura: Mutex<bool>,
    }

    impl SistemaFalso {
        pub fn com(valores: &[(Local, Valor)]) -> Self {
            let s = SistemaFalso::default();
            s.valores.lock().unwrap().extend(valores.iter().copied());
            s
        }
        pub fn valor(&self, l: &Local) -> Option<Valor> {
            self.valores.lock().unwrap().get(l).copied()
        }
    }

    impl Sistema for SistemaFalso {
        fn ler(&self, local: &Local) -> Result<Option<Valor>, String> {
            if *self.falhar_leitura.lock().unwrap() {
                return Err("leitura recusada".into());
            }
            Ok(self.valor(local))
        }
        fn escrever(&self, local: &Local, valor: Option<Valor>) -> Result<(), String> {
            let mut escritas = self.escritas.lock().unwrap();
            let mut falhar = self.falhar_na_escrita.lock().unwrap();
            if *falhar == Some(escritas.len()) {
                // Falha uma vez só: a devolução do que já mudou (rollback) precisa conseguir escrever
                *falhar = None;
                return Err("acesso negado".into());
            }
            if self.falhar_sempre_apos.lock().unwrap().is_some_and(|n| escritas.len() >= n) {
                return Err("acesso negado".into());
            }
            escritas.push((*local, valor));
            let mut v = self.valores.lock().unwrap();
            match valor {
                Some(x) => v.insert(*local, x),
                None => v.remove(local),
            };
            Ok(())
        }
    }

    pub fn db() -> Mutex<Db> {
        Mutex::new(Db::abrir(std::path::Path::new(":memory:")).unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::teste::*;
    use super::*;

    fn dicas() -> &'static Definicao {
        definicao(Ajuste::Dicas, So::Windows).unwrap()
    }

    #[test]
    fn cada_ajuste_existe_em_exatamente_um_so() {
        for a in Ajuste::TODOS {
            let n = [So::Windows, So::MacOs].into_iter().filter(|s| definicao(a, *s).is_some()).count();
            assert_eq!(n, 1, "{a:?}");
        }
        assert_eq!(definicoes(So::Windows).count(), 5);
        assert_eq!(definicoes(So::MacOs).count(), 2);
        assert_eq!(definicoes(So::Outro).count(), 0);
    }

    #[test]
    fn aplicar_grava_o_anterior_antes_e_depois_escreve_o_valor_do_ajuste() {
        let sis = SistemaFalso::com(&[(dicas().entradas[0].local, Valor::Numero(1))]);
        let db = db();
        let r = aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 100).unwrap();
        assert_eq!(r.estado, EstadoAplicacao::Aplicado);
        let reg = registro::buscar(&travar(&db), r.registro_id.unwrap()).unwrap().unwrap();
        assert_eq!(reg.estado, EstadoRegistro::Aplicado);
        // O anterior guardado: a 1ª entrada valia 1 e as outras não existiam
        let guardado: Vec<Option<Valor>> = serde_json::from_str(&reg.anterior).unwrap();
        assert_eq!(guardado, vec![Some(Valor::Numero(1)), None, None, None]);
        for e in dicas().entradas {
            assert_eq!(sis.valor(&e.local), Some(Valor::Numero(0)));
        }
    }

    #[test]
    fn registro_e_gravado_antes_da_primeira_escrita() {
        // A escrita 0 falha: o registro já existia e termina como `falhou`
        let sis = SistemaFalso::default();
        *sis.falhar_na_escrita.lock().unwrap() = Some(0);
        let db = db();
        let e = aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 100).unwrap_err();
        assert!(e.contains("Nada foi alterado"));
        let reg = registro::buscar(&travar(&db), 1).unwrap().expect("registro gravado antes da escrita");
        assert_eq!(reg.estado, EstadoRegistro::Falhou);
        assert!(registro::ultimo_desfazivel(&travar(&db), "dicas").unwrap().is_none(), "falhou não é desfazível");
        assert!(sis.valores.lock().unwrap().is_empty());
    }

    #[test]
    fn falha_no_meio_devolve_o_que_ja_mudou() {
        let primeira = dicas().entradas[0].local;
        let sis = SistemaFalso::com(&[(primeira, Valor::Numero(1))]);
        *sis.falhar_na_escrita.lock().unwrap() = Some(2); // 3ª escrita
        let db = db();
        assert!(aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 100).is_err());
        assert_eq!(sis.valor(&primeira), Some(Valor::Numero(1)), "voltou ao valor de antes");
        assert_eq!(sis.valor(&dicas().entradas[1].local), None, "o que não existia voltou a não existir");
    }

    #[test]
    fn falha_na_devolucao_mantem_pendente_e_o_erro_nao_diz_que_nada_mudou() {
        let primeira = dicas().entradas[0].local;
        let sis = SistemaFalso::com(&[(primeira, Valor::Numero(1))]);
        *sis.falhar_na_escrita.lock().unwrap() = Some(2);
        *sis.falhar_sempre_apos.lock().unwrap() = Some(2); // a devolução também é recusada
        let db = db();
        let e = aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 100).unwrap_err();
        assert!(!e.contains("Nada foi alterado"), "{e}");
        assert!(e.contains("Desfazer"), "{e}");
        let reg = registro::buscar(&travar(&db), 1).unwrap().unwrap();
        assert_eq!(reg.estado, EstadoRegistro::Pendente);
        assert!(registro::ultimo_desfazivel(&travar(&db), "dicas").unwrap().is_some(), "Desfazer continua disponível");
        // Quando o sistema volta a aceitar escrita, o Desfazer restaura o valor de antes
        *sis.falhar_sempre_apos.lock().unwrap() = None;
        restaurar(&sis, So::Windows, &reg).unwrap();
        assert_eq!(sis.valor(&primeira), Some(Valor::Numero(1)));
        assert_eq!(sis.valor(&dicas().entradas[1].local), None);
    }

    #[test]
    fn desfazer_restaura_o_anterior_inclusive_o_que_nao_existia() {
        let primeira = dicas().entradas[0].local;
        let sis = SistemaFalso::com(&[(primeira, Valor::Numero(1))]);
        let db = db();
        let r = aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 100).unwrap();
        let reg = registro::buscar(&travar(&db), r.registro_id.unwrap()).unwrap().unwrap();
        restaurar(&sis, So::Windows, &reg).unwrap();
        assert_eq!(sis.valor(&primeira), Some(Valor::Numero(1)));
        for e in &dicas().entradas[1..] {
            assert_eq!(sis.valor(&e.local), None);
        }
    }

    #[test]
    fn aplicar_de_novo_nao_sobrescreve_o_anterior_com_o_valor_otimizado() {
        let sis = SistemaFalso::default();
        let db = db();
        aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 100).unwrap();
        let r = aplicar(&sis, &db, So::Windows, Ajuste::Dicas, None, 101).unwrap();
        assert_eq!(r.estado, EstadoAplicacao::JaAplicado);
        assert!(r.registro_id.is_none());
        assert_eq!(sis.escritas.lock().unwrap().len(), 4, "nenhuma escrita nova");
    }

    #[test]
    fn leitura_que_falha_impede_aplicar_e_aparece_na_lista() {
        let sis = SistemaFalso::default();
        *sis.falhar_leitura.lock().unwrap() = true;
        let db = db();
        assert!(aplicar(&sis, &db, So::Windows, Ajuste::GameDvr, None, 1).is_err());
        assert!(sis.escritas.lock().unwrap().is_empty());
        let lista = listar(&sis, &db, So::Windows);
        assert!(lista.iter().all(|i| i.erro_leitura.is_some() && !i.aplicado));
    }

    #[test]
    fn ajuste_de_outro_so_e_recusado() {
        let sis = SistemaFalso::default();
        let db = db();
        assert!(aplicar(&sis, &db, So::Windows, Ajuste::AnimacoesDock, None, 1).is_err());
        assert!(aplicar(&sis, &db, So::MacOs, Ajuste::GameDvr, None, 1).is_err());
        assert!(aplicar(&sis, &db, So::Outro, Ajuste::Dicas, None, 1).is_err());
    }

    #[test]
    fn lista_mostra_aplicado_e_oferece_desfazer_so_enquanto_aplicado() {
        let sis = SistemaFalso::default();
        let db = db();
        let antes = listar(&sis, &db, So::Windows);
        assert!(antes.iter().all(|i| !i.aplicado && i.registro_id.is_none() && !i.exige_admin));
        let r = aplicar(&sis, &db, So::Windows, Ajuste::Transparencia, None, 50).unwrap();
        let item = listar(&sis, &db, So::Windows).into_iter().find(|i| i.ajuste == Ajuste::Transparencia).unwrap();
        assert!(item.aplicado);
        assert_eq!(item.registro_id, r.registro_id);
        assert_eq!(item.aplicado_em, Some(50));
        // Alguém mexeu por fora e voltou o valor: o app não finge que continua aplicado
        sis.escrever(&definicao(Ajuste::Transparencia, So::Windows).unwrap().entradas[0].local, Some(Valor::Numero(1))).unwrap();
        let item = listar(&sis, &db, So::Windows).into_iter().find(|i| i.ajuste == Ajuste::Transparencia).unwrap();
        assert!(!item.aplicado && item.registro_id.is_none());
    }

    #[test]
    fn restaurar_recusa_registro_ilegivel_ou_de_outro_formato() {
        let sis = SistemaFalso::default();
        let mut reg = Registro {
            id: 1,
            lote_id: None,
            criado_em: 0,
            tipo: TipoRegistro::Ajuste,
            alvo: "dicas".into(),
            anterior: "isto não é json".into(),
            estado: EstadoRegistro::Aplicado,
        };
        assert!(restaurar(&sis, So::Windows, &reg).is_err());
        reg.anterior = "[null]".into(); // 1 valor para 4 entradas
        assert!(restaurar(&sis, So::Windows, &reg).is_err());
        reg.alvo = "inexistente".into();
        assert!(restaurar(&sis, So::Windows, &reg).is_err());
        assert!(sis.escritas.lock().unwrap().is_empty());
    }
}
