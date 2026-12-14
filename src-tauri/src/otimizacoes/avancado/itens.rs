//! Lista fechada do Avançado (RN24b): 4 itens do registro da máquina (HKLM), com o valor que cada
//! um coloca, o limite de cada valor e as "sondas" que dizem quando o item está indisponível
//! (política ou BIOS). Nada aqui escreve: quem escreve é o processo elevado (`elevacao`).

use crate::otimizacoes::tipos::{Risco, So};
use serde::{Deserialize, Serialize};

// PREMISSA: todas as chaves, nomes e valores desta lista vêm do conhecimento geral do Windows, não
// de documentação do projeto (RN24b.7). Conferir numa VM com Windows 10 e 11 (inclusive Home)
// antes de publicar: HAGS (HwSchMode), telemetria (AllowTelemetry, só vale 0 em edições
// Enterprise/Education; em Home/Pro o Windows trata como "básico"), VBS/HVCI e mitigações.
// Confirmar com: dono

/// Texto padrão do aviso de risco alto (RN24b.2)
pub const AVISO_RISCO_ALTO: &str = "Isso reduz a segurança do Windows.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemAvancado {
    Telemetria,
    Hags,
    VbsHvci,
    MitigacoesCpu,
}

impl ItemAvancado {
    pub const TODOS: [ItemAvancado; 4] =
        [ItemAvancado::Telemetria, ItemAvancado::Hags, ItemAvancado::VbsHvci, ItemAvancado::MitigacoesCpu];

    /// Texto gravado no registro e na linha de comando do processo elevado (nunca muda)
    pub fn texto(self) -> &'static str {
        match self {
            ItemAvancado::Telemetria => "telemetria",
            ItemAvancado::Hags => "hags",
            ItemAvancado::VbsHvci => "vbs_hvci",
            ItemAvancado::MitigacoesCpu => "mitigacoes_cpu",
        }
    }

    pub fn de_texto(t: &str) -> Option<ItemAvancado> {
        ItemAvancado::TODOS.into_iter().find(|i| i.texto() == t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Acao {
    Aplicar,
    Desfazer,
}

impl Acao {
    pub fn texto(self) -> &'static str {
        match self {
            Acao::Aplicar => "aplicar",
            Acao::Desfazer => "desfazer",
        }
    }

    pub fn de_texto(t: &str) -> Option<Acao> {
        [Acao::Aplicar, Acao::Desfazer].into_iter().find(|a| a.texto() == t)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quando {
    NaHora,
    AposReiniciar,
}

/// Valor DWORD em HKEY_LOCAL_MACHINE
#[derive(Debug, Clone, Copy)]
pub struct Entrada {
    pub caminho: &'static str,
    pub nome: &'static str,
    /// Valor que o item coloca
    pub aplicado: u32,
    /// Maior valor aceito (para guardar e restaurar); acima disso o app não mexe
    pub maximo: u32,
}

#[derive(Debug, Clone, Copy)]
pub enum Condicao {
    Presente,
    Igual(u32),
}

/// Se a condição vale, o item fica indisponível com este motivo
#[derive(Debug, Clone, Copy)]
pub struct Sonda {
    pub caminho: &'static str,
    pub nome: &'static str,
    pub condicao: Condicao,
    pub motivo: &'static str,
}

#[derive(Debug)]
pub struct Definicao {
    pub item: ItemAvancado,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub risco: Risco,
    pub quando: Quando,
    pub entradas: &'static [Entrada],
    pub sondas: &'static [Sonda],
}

const DEVICE_GUARD: &str = "SYSTEM\\CurrentControlSet\\Control\\DeviceGuard";
const HVCI: &str = "SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity";
const MEMORIA: &str = "SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management";

pub static DEFINICOES: [Definicao; 4] = [
    Definicao {
        item: ItemAvancado::Telemetria,
        titulo: "Telemetria opcional",
        descricao: "Reduz o envio de dados de uso à Microsoft.",
        risco: Risco::Medio,
        quando: Quando::NaHora,
        entradas: &[Entrada { caminho: "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection", nome: "AllowTelemetry", aplicado: 0, maximo: 3 }],
        sondas: &[],
    },
    Definicao {
        item: ItemAvancado::Hags,
        titulo: "Agendamento de GPU por hardware (HAGS)",
        descricao: "Deixa a placa de vídeo organizar a própria fila de quadros.",
        risco: Risco::Medio,
        quando: Quando::AposReiniciar,
        // PREMISSA: HwSchMode 2 liga e 1 desliga o HAGS; placa ou driver sem suporte ignora o valor
        entradas: &[Entrada { caminho: "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", nome: "HwSchMode", aplicado: 2, maximo: 2 }],
        sondas: &[],
    },
    Definicao {
        item: ItemAvancado::VbsHvci,
        titulo: "VBS / HVCI",
        descricao: "Desliga o isolamento de memória do Windows. Pode render mais FPS, com menos proteção.",
        risco: Risco::Alto,
        // PREMISSA: o quadro aprovado diz "vale na hora"; na prática o Windows costuma pedir reinício
        quando: Quando::NaHora,
        entradas: &[
            Entrada { caminho: HVCI, nome: "Enabled", aplicado: 0, maximo: 1 },
            Entrada { caminho: DEVICE_GUARD, nome: "EnableVirtualizationBasedSecurity", aplicado: 0, maximo: 1 },
        ],
        sondas: &[
            // PREMISSA: "Locked" = 1 é o travamento por UEFI; a chave de política é a do Group Policy
            Sonda { caminho: HVCI, nome: "Locked", condicao: Condicao::Igual(1), motivo: "o BIOS mantém este recurso travado." },
            Sonda {
                caminho: "SOFTWARE\\Policies\\Microsoft\\Windows\\DeviceGuard",
                nome: "EnableVirtualizationBasedSecurity",
                condicao: Condicao::Presente,
                motivo: "a política da sua organização controla este recurso.",
            },
        ],
    },
    Definicao {
        item: ItemAvancado::MitigacoesCpu,
        titulo: "Mitigações de CPU",
        descricao: "Desliga correções de falhas como Spectre. Pode render mais FPS, com menos proteção.",
        risco: Risco::Alto,
        quando: Quando::AposReiniciar,
        // PREMISSA: Override 3 com Mask 3 desliga as mitigações de Spectre v2 e Meltdown (como no
        // guia da Microsoft para servidores); o Windows cliente pode se comportar diferente
        entradas: &[
            Entrada { caminho: MEMORIA, nome: "FeatureSettingsOverride", aplicado: 3, maximo: u32::MAX },
            Entrada { caminho: MEMORIA, nome: "FeatureSettingsOverrideMask", aplicado: 3, maximo: u32::MAX },
        ],
        sondas: &[],
    },
];

pub fn definicao(item: ItemAvancado) -> &'static Definicao {
    // A lista tem um registro por item (um teste confere); o fallback nunca é usado
    DEFINICOES.iter().find(|d| d.item == item).unwrap_or(&DEFINICOES[0])
}

impl Definicao {
    /// Risco alto pede confirmação própria ao aplicar (RN24b.2)
    pub fn exige_confirmacao(&self) -> bool {
        self.risco == Risco::Alto
    }

    pub fn aviso(&self) -> Option<&'static str> {
        self.exige_confirmacao().then_some(AVISO_RISCO_ALTO)
    }
}

/// Acesso ao registro da máquina (HKLM). Leitura vale em qualquer processo; escrita só no elevado
pub trait RegistroMaquina: Send + Sync {
    fn ler(&self, caminho: &str, nome: &str) -> Result<Option<u32>, String>;
    /// `None` apaga o valor (ele não existia antes)
    fn escrever(&self, caminho: &str, nome: &str, valor: Option<u32>) -> Result<(), String>;
}

/// Valores atuais de todas as entradas do item, na ordem da definição
pub fn ler_item(reg: &dyn RegistroMaquina, def: &Definicao) -> Result<Vec<Option<u32>>, String> {
    def.entradas.iter().map(|e| reg.ler(e.caminho, e.nome)).collect()
}

/// Aplicado = todas as entradas já têm o valor do item
pub fn esta_aplicado(def: &Definicao, atuais: &[Option<u32>]) -> bool {
    atuais.len() == def.entradas.len() && def.entradas.iter().zip(atuais).all(|(e, a)| *a == Some(e.aplicado))
}

/// Valores que o app aceita guardar e restaurar: um por entrada e nenhum acima do máximo
pub fn validar_valores(def: &Definicao, valores: &[Option<u32>]) -> Result<(), String> {
    if valores.len() != def.entradas.len() {
        return Err("A quantidade de valores não combina com o item.".into());
    }
    for (e, v) in def.entradas.iter().zip(valores) {
        if v.is_some_and(|v| v > e.maximo) {
            return Err(format!("O valor de {} está fora do esperado; o app não mexe nele.", e.nome));
        }
    }
    Ok(())
}

/// `Some(motivo)` se a política ou o BIOS travam o item
pub fn indisponivel(reg: &dyn RegistroMaquina, def: &Definicao) -> Result<Option<String>, String> {
    for s in def.sondas {
        let lido = reg.ler(s.caminho, s.nome)?;
        let trava = match s.condicao {
            Condicao::Presente => lido.is_some(),
            Condicao::Igual(v) => lido == Some(v),
        };
        if trava {
            return Ok(Some(s.motivo.to_string()));
        }
    }
    Ok(None)
}

pub fn so_windows(so: So) -> Result<(), &'static str> {
    if so == So::Windows { Ok(()) } else { Err("Só Windows.") }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Mito {
    pub titulo: &'static str,
    pub motivo: &'static str,
    pub selo: &'static str,
}

const SELO: &str = "Sem ganho comprovado";

/// Cinco cartões fixos, sem ação (RN24b.5). O texto não diz "medimos": o app não mede
pub const MITOS: [Mito; 5] = [
    Mito { titulo: "Limpar a RAM a cada minuto", motivo: "O Windows já devolve a memória sozinho quando outro programa pede.", selo: SELO },
    Mito { titulo: "Desfragmentar o SSD", motivo: "Em SSD não muda a velocidade e gasta vida útil.", selo: SELO },
    Mito { titulo: "Apagar a pasta Prefetch", motivo: "O Windows recria a pasta e o próximo início pode ficar mais lento.", selo: SELO },
    Mito { titulo: "Desligar o arquivo de paginação", motivo: "Com RAM de sobra não acelera, e programas podem fechar sozinhos.", selo: SELO },
    Mito { titulo: "Desligar todos os serviços do Windows", motivo: "Quebra recursos e não há ganho comprovado em jogos.", selo: SELO },
];

#[cfg(test)]
pub mod teste {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Registro falso na memória; `falhar_escrita` simula acesso negado
    #[derive(Default)]
    pub struct RegistroFalso {
        pub valores: Mutex<HashMap<(String, String), u32>>,
        pub falhar_escrita: Mutex<bool>,
        pub escritas: Mutex<u32>,
    }

    impl RegistroFalso {
        pub fn definir(&self, caminho: &str, nome: &str, v: u32) {
            self.valores.lock().unwrap().insert((caminho.into(), nome.into()), v);
        }
        pub fn valor(&self, caminho: &str, nome: &str) -> Option<u32> {
            self.valores.lock().unwrap().get(&(caminho.to_string(), nome.to_string())).copied()
        }
    }

    impl RegistroMaquina for RegistroFalso {
        fn ler(&self, caminho: &str, nome: &str) -> Result<Option<u32>, String> {
            Ok(self.valor(caminho, nome))
        }
        fn escrever(&self, caminho: &str, nome: &str, valor: Option<u32>) -> Result<(), String> {
            if *self.falhar_escrita.lock().unwrap() {
                return Err("acesso negado".into());
            }
            *self.escritas.lock().unwrap() += 1;
            let mut v = self.valores.lock().unwrap();
            match valor {
                Some(x) => v.insert((caminho.into(), nome.into()), x),
                None => v.remove(&(caminho.to_string(), nome.to_string())),
            };
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::teste::*;
    use super::*;

    #[test]
    fn lista_fechada_tem_os_4_itens_e_cada_um_uma_vez() {
        assert_eq!(DEFINICOES.len(), 4);
        for i in ItemAvancado::TODOS {
            assert_eq!(DEFINICOES.iter().filter(|d| d.item == i).count(), 1, "{i:?}");
            assert_eq!(ItemAvancado::de_texto(i.texto()), Some(i));
            assert_eq!(serde_json::to_string(&i).unwrap(), format!("\"{}\"", i.texto()));
        }
        assert_eq!(ItemAvancado::de_texto("rm -rf"), None);
        assert_eq!(ItemAvancado::de_texto(""), None);
        assert_eq!(Acao::de_texto("aplicar"), Some(Acao::Aplicar));
        assert_eq!(Acao::de_texto("formatar"), None);
    }

    #[test]
    fn riscos_e_quando_valem_conforme_a_rn24b() {
        let d = |i| definicao(i);
        assert_eq!((d(ItemAvancado::Telemetria).risco, d(ItemAvancado::Telemetria).quando), (Risco::Medio, Quando::NaHora));
        assert_eq!((d(ItemAvancado::Hags).risco, d(ItemAvancado::Hags).quando), (Risco::Medio, Quando::AposReiniciar));
        assert_eq!(d(ItemAvancado::VbsHvci).risco, Risco::Alto);
        assert_eq!((d(ItemAvancado::MitigacoesCpu).risco, d(ItemAvancado::MitigacoesCpu).quando), (Risco::Alto, Quando::AposReiniciar));
        assert!(d(ItemAvancado::VbsHvci).exige_confirmacao() && d(ItemAvancado::MitigacoesCpu).exige_confirmacao());
        assert!(!d(ItemAvancado::Hags).exige_confirmacao() && d(ItemAvancado::Hags).aviso().is_none());
        assert_eq!(d(ItemAvancado::VbsHvci).aviso(), Some(AVISO_RISCO_ALTO));
    }

    #[test]
    fn todo_valor_que_o_item_coloca_cabe_no_maximo() {
        for d in &DEFINICOES {
            for e in d.entradas {
                assert!(e.aplicado <= e.maximo, "{}", e.nome);
                assert!(!e.caminho.is_empty() && !e.nome.is_empty());
            }
        }
    }

    #[test]
    fn validar_valores_aceita_ausente_recusa_acima_do_maximo_e_tamanho_errado() {
        let hags = definicao(ItemAvancado::Hags);
        assert!(validar_valores(hags, &[None]).is_ok());
        assert!(validar_valores(hags, &[Some(1)]).is_ok());
        assert!(validar_valores(hags, &[Some(2)]).is_ok());
        assert!(validar_valores(hags, &[Some(3)]).is_err());
        assert!(validar_valores(hags, &[]).is_err());
        assert!(validar_valores(hags, &[None, None]).is_err());
        assert!(validar_valores(definicao(ItemAvancado::MitigacoesCpu), &[Some(u32::MAX), None]).is_ok());
    }

    #[test]
    fn aplicado_exige_todas_as_entradas_no_valor_do_item() {
        let vbs = definicao(ItemAvancado::VbsHvci);
        assert!(esta_aplicado(vbs, &[Some(0), Some(0)]));
        assert!(!esta_aplicado(vbs, &[Some(0), None]), "chave ausente não conta como aplicado");
        assert!(!esta_aplicado(vbs, &[Some(0), Some(1)]));
        assert!(!esta_aplicado(vbs, &[Some(0)]), "tamanho errado");
    }

    #[test]
    fn leitura_devolve_ausente_e_presente_na_ordem() {
        let reg = RegistroFalso::default();
        let vbs = definicao(ItemAvancado::VbsHvci);
        assert_eq!(ler_item(&reg, vbs).unwrap(), vec![None, None]);
        reg.definir(vbs.entradas[1].caminho, vbs.entradas[1].nome, 1);
        assert_eq!(ler_item(&reg, vbs).unwrap(), vec![None, Some(1)]);
    }

    #[test]
    fn vbs_fica_indisponivel_por_bios_ou_por_politica_com_o_motivo() {
        let reg = RegistroFalso::default();
        let vbs = definicao(ItemAvancado::VbsHvci);
        assert_eq!(indisponivel(&reg, vbs).unwrap(), None);
        reg.definir(HVCI, "Locked", 0);
        assert_eq!(indisponivel(&reg, vbs).unwrap(), None, "Locked = 0 não trava");
        reg.definir(HVCI, "Locked", 1);
        assert!(indisponivel(&reg, vbs).unwrap().unwrap().contains("BIOS"));
        reg.definir(HVCI, "Locked", 0);
        reg.definir("SOFTWARE\\Policies\\Microsoft\\Windows\\DeviceGuard", "EnableVirtualizationBasedSecurity", 0);
        assert!(indisponivel(&reg, vbs).unwrap().unwrap().contains("política"));
        assert_eq!(indisponivel(&reg, definicao(ItemAvancado::Hags)).unwrap(), None);
    }

    #[test]
    fn mitos_sao_cinco_fixos_com_o_selo() {
        assert_eq!(MITOS.len(), 5);
        assert!(MITOS.iter().all(|m| m.selo == "Sem ganho comprovado"));
        assert_eq!(MITOS[0].titulo, "Limpar a RAM a cada minuto");
        assert_eq!(MITOS[4].titulo, "Desligar todos os serviços do Windows");
        assert!(MITOS.iter().all(|m| !m.motivo.to_lowercase().contains("medimos")));
    }

    #[test]
    fn so_windows_recusa_mac_e_outros() {
        assert!(so_windows(So::Windows).is_ok());
        assert_eq!(so_windows(So::MacOs), Err("Só Windows."));
        assert!(so_windows(So::Outro).is_err());
    }
}
