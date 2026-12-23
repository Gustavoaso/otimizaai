//! Lista fechada do Modo mínimo (RN24d, D-080): serviços do Windows que podem passar a "Desativado"
//! (`Start` = 4 no registro). Só o que está aqui existe: o grupo "Nunca" (Defender, firewall,
//! Windows Update, anticheat, drivers de vídeo, áudio, Themes) não tem item, e a tela só manda os
//! ids deste enum, nunca um nome de serviço (D-035, RN27). Nada aqui escreve.

use crate::otimizacoes::avancado::itens::RegistroMaquina;
use serde::{Deserialize, Serialize};

// PREMISSA: os nomes dos serviços e os valores de `Start` (0 boot, 1 sistema, 2 automático, 3 manual,
// 4 desativado) vêm do conhecimento geral do Windows e do Atlas OS (`docs/services-startup-policy.md`),
// não de conferência neste projeto (RN24d.7). Conferir numa VM com Windows 10 e 11 (inclusive Home):
// há serviços que não existem em todas as edições (o app ignora o que não existe).
// Confirmar com: dono

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemMinimo {
    Fax,
    RetailDemo,
    DiagTrack,
    Localizacao,
    Mapas,
    Pca,
    Impressao,
    Busca,
    Bluetooth,
    Xbox,
    TabletInput,
}

impl ItemMinimo {
    /// Ordem canônica (a da tela e a da linha de comando do processo elevado)
    pub const TODOS: [ItemMinimo; 11] = [
        ItemMinimo::Fax,
        ItemMinimo::RetailDemo,
        ItemMinimo::DiagTrack,
        ItemMinimo::Localizacao,
        ItemMinimo::Mapas,
        ItemMinimo::Pca,
        ItemMinimo::Impressao,
        ItemMinimo::Busca,
        ItemMinimo::Bluetooth,
        ItemMinimo::Xbox,
        ItemMinimo::TabletInput,
    ];

    /// Texto gravado no registro de otimizações e na linha de comando (nunca muda)
    pub fn texto(self) -> &'static str {
        match self {
            ItemMinimo::Fax => "fax",
            ItemMinimo::RetailDemo => "retail_demo",
            ItemMinimo::DiagTrack => "diag_track",
            ItemMinimo::Localizacao => "localizacao",
            ItemMinimo::Mapas => "mapas",
            ItemMinimo::Pca => "pca",
            ItemMinimo::Impressao => "impressao",
            ItemMinimo::Busca => "busca",
            ItemMinimo::Bluetooth => "bluetooth",
            ItemMinimo::Xbox => "xbox",
            ItemMinimo::TabletInput => "tablet_input",
        }
    }

    pub fn de_texto(t: &str) -> Option<ItemMinimo> {
        ItemMinimo::TODOS.into_iter().find(|i| i.texto() == t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Grupo {
    /// Vem marcado por padrão
    Seguro,
    /// Vem desmarcado: o usuário marca o que quiser
    DependeDoUso,
}

#[derive(Debug)]
pub struct Definicao {
    pub item: ItemMinimo,
    pub grupo: Grupo,
    pub titulo: &'static str,
    pub descricao: &'static str,
    /// O que o usuário perde (mostrado na confirmação)
    pub perde: &'static str,
    /// Nomes dos serviços em `HKLM\SYSTEM\CurrentControlSet\Services\<nome>`
    pub servicos: &'static [&'static str],
}

pub static DEFINICOES: [Definicao; 11] = [
    Definicao { item: ItemMinimo::Fax, grupo: Grupo::Seguro, titulo: "Fax", descricao: "Serviço de fax do Windows.", perde: "Enviar e receber fax pelo Windows.", servicos: &["Fax"] },
    Definicao {
        item: ItemMinimo::RetailDemo,
        grupo: Grupo::Seguro,
        titulo: "Demonstração de loja",
        descricao: "Modo de demonstração usado em computadores de vitrine.",
        perde: "Nada no uso normal: é um modo de loja.",
        servicos: &["RetailDemo"],
    },
    Definicao {
        item: ItemMinimo::DiagTrack,
        grupo: Grupo::Seguro,
        titulo: "Telemetria (experiências conectadas)",
        descricao: "Envia dados de diagnóstico e de uso à Microsoft.",
        perde: "Parte dos relatórios de erro e de diagnóstico deixa de ser enviada à Microsoft.",
        servicos: &["DiagTrack"],
    },
    Definicao {
        item: ItemMinimo::Localizacao,
        grupo: Grupo::DependeDoUso,
        titulo: "Localização",
        descricao: "Informa a localização do computador a apps e ao Windows.",
        perde: "Apps de clima e mapas deixam de saber onde você está; o fuso horário automático pode parar.",
        servicos: &["lfsvc"],
    },
    Definicao {
        item: ItemMinimo::Mapas,
        grupo: Grupo::DependeDoUso,
        titulo: "Mapas",
        descricao: "Baixa e atualiza mapas para uso sem internet.",
        perde: "Mapas offline do Windows deixam de ser baixados e atualizados.",
        servicos: &["MapsBroker"],
    },
    Definicao {
        item: ItemMinimo::Pca,
        grupo: Grupo::DependeDoUso,
        titulo: "Assistente de compatibilidade de programas",
        descricao: "Detecta programas antigos com problema no Windows atual.",
        perde: "Os avisos e ajustes automáticos para programas antigos deixam de aparecer.",
        servicos: &["PcaSvc"],
    },
    Definicao {
        item: ItemMinimo::Impressao,
        grupo: Grupo::DependeDoUso,
        titulo: "Impressão",
        descricao: "Fila de impressão do Windows (Spooler).",
        perde: "Não dá para imprimir, nem em impressora virtual de PDF, até religar.",
        servicos: &["Spooler"],
    },
    Definicao {
        item: ItemMinimo::Busca,
        grupo: Grupo::DependeDoUso,
        titulo: "Busca do Windows",
        descricao: "Indexa arquivos e e-mails para a busca ser rápida.",
        perde: "A busca do Windows e do Explorador de Arquivos fica mais lenta e sem índice.",
        servicos: &["WSearch"],
    },
    Definicao {
        item: ItemMinimo::Bluetooth,
        grupo: Grupo::DependeDoUso,
        titulo: "Bluetooth",
        descricao: "Serviço de suporte a Bluetooth.",
        perde: "Fones, controles e mouses por Bluetooth deixam de conectar.",
        servicos: &["bthserv"],
    },
    Definicao {
        item: ItemMinimo::Xbox,
        grupo: Grupo::DependeDoUso,
        titulo: "Xbox",
        descricao: "Serviços de conta, salvamento na nuvem e acessórios do Xbox.",
        perde: "Login Xbox, salvamento na nuvem de jogos da Microsoft Store e do Game Pass, e acessórios Xbox.",
        servicos: &["XblAuthManager", "XblGameSave", "XboxGipSvc", "XboxNetApiSvc"],
    },
    Definicao {
        item: ItemMinimo::TabletInput,
        grupo: Grupo::DependeDoUso,
        titulo: "Caneta e teclado de toque",
        descricao: "Suporte a caneta, escrita à mão e teclado de toque.",
        perde: "Caneta, escrita à mão e teclado de toque deixam de funcionar.",
        servicos: &["TabletInputService"],
    },
];

pub fn definicao(item: ItemMinimo) -> &'static Definicao {
    // Um registro por item (um teste confere); o fallback nunca é usado
    DEFINICOES.iter().find(|d| d.item == item).unwrap_or(&DEFINICOES[0])
}

impl Definicao {
    pub fn marcado_por_padrao(&self) -> bool {
        self.grupo == Grupo::Seguro
    }
}

/// Perfis (premissa, RN24d.2): seleções pré-definidas; o usuário ainda marca e desmarca o que quiser
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Perfil {
    Jogo,
    Trabalho,
}

impl Perfil {
    pub const TODOS: [Perfil; 2] = [Perfil::Jogo, Perfil::Trabalho];

    pub fn titulo(self) -> &'static str {
        match self {
            Perfil::Jogo => "Jogo",
            Perfil::Trabalho => "Trabalho",
        }
    }

    // PREMISSA: a RN24d.2 diz "Jogo = Seguro, Xbox desmarcado" e "Trabalho = Seguro, impressão e
    // Bluetooth mantidos". Lido como: o perfil marca o grupo Seguro e todo o "depende do uso",
    // menos o que a frase manda manter. Sem essa leitura, os dois perfis seriam iguais ao padrão.
    // Confirmar com: dono
    fn mantidos(self) -> &'static [ItemMinimo] {
        match self {
            Perfil::Jogo => &[ItemMinimo::Xbox],
            Perfil::Trabalho => &[ItemMinimo::Impressao, ItemMinimo::Bluetooth],
        }
    }

    pub fn itens(self) -> Vec<ItemMinimo> {
        ItemMinimo::TODOS.into_iter().filter(|i| !self.mantidos().contains(i)).collect()
    }
}

// ---- Registro dos serviços ----

pub const START_DESATIVADO: u32 = 4;
/// Maior `Start` aceito para guardar e restaurar (0 a 4); acima disso o app não mexe
pub const START_MAXIMO: u32 = 4;
/// `DelayedAutoStart` é 0 ou 1
pub const DELAYED_MAXIMO: u32 = 1;

pub fn caminho_servico(nome: &str) -> String {
    format!("SYSTEM\\CurrentControlSet\\Services\\{nome}")
}

/// Valor anterior de um serviço, guardado antes de mexer (RN20, RN24d.3). Vai para o registro de
/// otimizações em JSON, com o nome do serviço para a restauração conferir contra a lista fechada
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServicoAnterior {
    pub servico: String,
    pub start: u32,
    /// `None` = o valor `DelayedAutoStart` não existia
    pub delayed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeituraServico {
    pub nome: &'static str,
    /// `None` = o serviço não existe nesta edição do Windows
    pub start: Option<u32>,
    pub delayed: Option<u32>,
}

pub fn ler_item(reg: &dyn RegistroMaquina, def: &Definicao) -> Result<Vec<LeituraServico>, String> {
    def.servicos
        .iter()
        .map(|nome| {
            let caminho = caminho_servico(nome);
            let start = reg.ler(&caminho, "Start")?;
            let delayed = if start.is_some() { reg.ler(&caminho, "DelayedAutoStart")? } else { None };
            Ok(LeituraServico { nome, start, delayed })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoItem {
    /// Nenhum serviço presente está desativado
    Ativo,
    /// Alguns, não todos
    Parcial,
    Desligado,
    /// Nenhum dos serviços existe nesta edição do Windows
    Indisponivel,
}

pub fn estado_item(leituras: &[LeituraServico]) -> EstadoItem {
    let presentes: Vec<u32> = leituras.iter().filter_map(|l| l.start).collect();
    let desligados = presentes.iter().filter(|s| **s == START_DESATIVADO).count();
    match (presentes.len(), desligados) {
        (0, _) => EstadoItem::Indisponivel,
        (n, d) if d == n => EstadoItem::Desligado,
        (_, 0) => EstadoItem::Ativo,
        _ => EstadoItem::Parcial,
    }
}

/// Serviços que o app desligaria agora, com o valor atual (o que vai para o Desfazer). Recusa um
/// valor que o app não saberia restaurar
pub fn a_desligar(leituras: &[LeituraServico]) -> Result<Vec<ServicoAnterior>, String> {
    let mut saida = vec![];
    for l in leituras {
        let Some(start) = l.start else { continue };
        if start > START_MAXIMO || l.delayed.is_some_and(|d| d > DELAYED_MAXIMO) {
            return Err(format!("O valor atual de {} está fora do esperado; o app não mexe nele.", l.nome));
        }
        if start != START_DESATIVADO {
            saida.push(ServicoAnterior { servico: l.nome.to_string(), start, delayed: l.delayed });
        }
    }
    Ok(saida)
}

/// Valida um anterior guardado contra a lista fechada do item (o JSON vem do banco, não é confiável)
pub fn validar_anterior(def: &Definicao, a: &ServicoAnterior) -> Result<&'static str, String> {
    let nome = def.servicos.iter().find(|s| **s == a.servico).ok_or("O valor anterior guardado cita um serviço fora da lista.")?;
    if a.start > START_MAXIMO || a.delayed.is_some_and(|d| d > DELAYED_MAXIMO) {
        return Err(format!("O valor anterior de {nome} está fora do esperado; o app não mexe nele."));
    }
    Ok(nome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leitura(nome: &'static str, start: Option<u32>, delayed: Option<u32>) -> LeituraServico {
        LeituraServico { nome, start, delayed }
    }

    #[test]
    fn a_lista_tem_um_registro_por_item_na_ordem_e_texto_combina_com_a_tela() {
        assert_eq!(DEFINICOES.len(), ItemMinimo::TODOS.len());
        for (d, i) in DEFINICOES.iter().zip(ItemMinimo::TODOS) {
            assert_eq!(d.item, i);
            assert_eq!(ItemMinimo::de_texto(i.texto()), Some(i));
            assert_eq!(serde_json::to_string(&i).unwrap(), format!("\"{}\"", i.texto()));
            assert!(!d.servicos.is_empty());
            // Nome de serviço vira parte de um caminho: só letras e números
            assert!(d.servicos.iter().all(|s| s.bytes().all(|b| b.is_ascii_alphanumeric())), "{i:?}");
        }
    }

    #[test]
    fn id_fora_da_lista_e_rejeitado() {
        for lixo in ["\"WinDefend\"", "\"windefend\"", "\"Spooler\"", "\"\"", "\"fax \"", "\"../fax\"", "7", "null"] {
            assert!(serde_json::from_str::<ItemMinimo>(lixo).is_err(), "{lixo}");
        }
        assert_eq!(ItemMinimo::de_texto("sc stop x"), None);
        assert_eq!(ItemMinimo::de_texto(""), None);
        assert_eq!(serde_json::from_str::<ItemMinimo>("\"fax\"").unwrap(), ItemMinimo::Fax);
    }

    #[test]
    fn itens_nunca_nao_existem_na_lista() {
        // Defender, firewall, Windows Update, anticheat, drivers de vídeo, áudio e Themes
        let nunca = [
            "WinDefend", "WdNisSvc", "Sense", "SecurityHealthService", "mpssvc", "BFE", "wuauserv", "UsoSvc", "WaaSMedicSvc", "BITS", "EasyAntiCheat",
            "EasyAntiCheat_EOS", "BEService", "vgc", "vgk", "FACEIT", "nvlddmkm", "NVDisplay.ContainerLocalSystem", "amdkmdag", "AMD External Events Utility",
            "Audiosrv", "AudioEndpointBuilder", "Themes",
        ];
        for d in &DEFINICOES {
            for s in d.servicos {
                assert!(!nunca.iter().any(|n| n.eq_ignore_ascii_case(s)), "{s} é do grupo Nunca");
            }
        }
        for n in nunca {
            assert!(ItemMinimo::de_texto(n).is_none() && ItemMinimo::de_texto(&n.to_lowercase()).is_none(), "{n}");
        }
    }

    #[test]
    fn seguro_vem_marcado_e_depende_do_uso_vem_desmarcado() {
        let seguros: Vec<_> = DEFINICOES.iter().filter(|d| d.marcado_por_padrao()).map(|d| d.item).collect();
        assert_eq!(seguros, vec![ItemMinimo::Fax, ItemMinimo::RetailDemo, ItemMinimo::DiagTrack]);
        assert_eq!(DEFINICOES.iter().filter(|d| d.grupo == Grupo::DependeDoUso).count(), 8);
    }

    #[test]
    fn perfis_marcam_o_seguro_e_mantem_o_que_a_regra_manda() {
        let jogo = Perfil::Jogo.itens();
        assert!(!jogo.contains(&ItemMinimo::Xbox));
        assert!(jogo.contains(&ItemMinimo::Fax) && jogo.contains(&ItemMinimo::DiagTrack) && jogo.contains(&ItemMinimo::Busca));
        let trabalho = Perfil::Trabalho.itens();
        assert!(!trabalho.contains(&ItemMinimo::Impressao) && !trabalho.contains(&ItemMinimo::Bluetooth));
        assert!(trabalho.contains(&ItemMinimo::Xbox) && trabalho.contains(&ItemMinimo::RetailDemo));
        for p in Perfil::TODOS {
            assert!(DEFINICOES.iter().filter(|d| d.marcado_por_padrao()).all(|d| p.itens().contains(&d.item)));
        }
    }

    #[test]
    fn estado_do_item_pelo_start_dos_servicos_presentes() {
        assert_eq!(estado_item(&[leitura("A", None, None)]), EstadoItem::Indisponivel);
        assert_eq!(estado_item(&[]), EstadoItem::Indisponivel);
        assert_eq!(estado_item(&[leitura("A", Some(3), None)]), EstadoItem::Ativo);
        assert_eq!(estado_item(&[leitura("A", Some(4), None), leitura("B", None, None)]), EstadoItem::Desligado);
        assert_eq!(estado_item(&[leitura("A", Some(4), None), leitura("B", Some(2), Some(1))]), EstadoItem::Parcial);
    }

    #[test]
    fn a_desligar_pula_ausente_e_ja_desligado_e_guarda_o_delayed() {
        let l = [leitura("A", Some(2), Some(1)), leitura("B", Some(4), None), leitura("C", None, None), leitura("D", Some(3), None)];
        let r = a_desligar(&l).unwrap();
        assert_eq!(
            r,
            vec![
                ServicoAnterior { servico: "A".into(), start: 2, delayed: Some(1) },
                ServicoAnterior { servico: "D".into(), start: 3, delayed: None }
            ]
        );
    }

    #[test]
    fn a_desligar_recusa_valor_que_o_app_nao_saberia_restaurar() {
        assert!(a_desligar(&[leitura("A", Some(5), None)]).is_err());
        assert!(a_desligar(&[leitura("A", Some(2), Some(2))]).is_err());
        assert!(a_desligar(&[leitura("A", Some(u32::MAX), None)]).is_err());
    }

    #[test]
    fn anterior_guardado_e_conferido_contra_a_lista_do_item() {
        let def = definicao(ItemMinimo::Xbox);
        let ok = ServicoAnterior { servico: "XblGameSave".into(), start: 3, delayed: None };
        assert_eq!(validar_anterior(def, &ok), Ok("XblGameSave"));
        for ruim in [
            ServicoAnterior { servico: "WinDefend".into(), start: 3, delayed: None },
            ServicoAnterior { servico: "".into(), start: 3, delayed: None },
            ServicoAnterior { servico: "XblGameSave".into(), start: 9, delayed: None },
            ServicoAnterior { servico: "XblGameSave".into(), start: 3, delayed: Some(7) },
        ] {
            assert!(validar_anterior(def, &ruim).is_err(), "{ruim:?}");
        }
    }
}
