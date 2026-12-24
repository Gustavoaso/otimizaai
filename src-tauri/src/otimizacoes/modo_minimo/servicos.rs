//! Parar e iniciar serviços na hora (RN24d.3 e .4, D-085). A decisão (o que fazer com cada serviço, o
//! que dizer depois de reler) é pura e testada no Linux; só `windows::ServicosSc` chama o `sc.exe`.
//! O nome que chega aqui sempre sai da lista fechada de `itens` (D-035): quem implementa a interface
//! recusa o que não está nela. Nunca se usa `/y` nem se derrubam serviços dependentes: se o Windows
//! não parar, a tela relata e o item fica "desligado; vale após reiniciar".

// O `sc.exe` só é chamado no Windows; nos outros sistemas as peças ficam só nos testes
#![cfg_attr(not(windows), allow(dead_code))]

use super::itens::servico_da_lista;

/// Situação de um serviço, lida do `sc.exe query` (a leitura não exige administrador)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoServico {
    Rodando,
    Parado,
    /// Iniciando, parando, pausado ou em transição: não se pode afirmar nem "rodando" nem "parado"
    Intermediario,
    /// O serviço não existe nesta edição do Windows
    Ausente,
}

/// Interface fina sobre o `sc.exe`: no Windows é `windows::ServicosSc`; nos testes, `teste::ServicosFalsos`
pub trait ServicosWindows: Send + Sync {
    fn estado(&self, nome: &str) -> Result<EstadoServico, String>;
    /// `sc.exe stop <nome>` e espera ficar STOPPED (prazo curto); erro se o Windows recusar ou não parar
    fn parar(&self, nome: &str) -> Result<(), String>;
    /// `sc.exe start <nome>` e espera ficar RUNNING (prazo curto); erro se o Windows recusar ou não iniciar
    fn iniciar(&self, nome: &str) -> Result<(), String>;
}

/// Lê a saída do `sc.exe query <nome>`. PREMISSA (conferir em VM Windows, inclusive em pt-BR): o número
/// do estado (1 = STOPPED, 4 = RUNNING, os demais são transições) vem na linha `STATE`/`ESTADO`, ou na
/// terceira linha (depois de SERVICE_NAME e TYPE); código de saída 1060 = o serviço não existe
pub fn interpretar_consulta(saida: &str, codigo: Option<i32>) -> Result<EstadoServico, String> {
    if codigo == Some(1060) {
        return Ok(EstadoServico::Ausente);
    }
    let linhas: Vec<&str> = saida.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let linha = linhas
        .iter()
        .find(|l| {
            let chave = l.split(':').next().unwrap_or("").to_uppercase();
            chave.trim() == "STATE" || chave.trim() == "ESTADO"
        })
        .or(linhas.get(2))
        .ok_or("O sc.exe não devolveu o estado do serviço.")?;
    let numero = linha.split_once(':').map(|(_, v)| v.trim()).and_then(|v| v.split_whitespace().next()).and_then(|n| n.parse::<u32>().ok());
    match numero {
        Some(1) => Ok(EstadoServico::Parado),
        Some(4) => Ok(EstadoServico::Rodando),
        Some(2 | 3 | 5 | 6 | 7) => Ok(EstadoServico::Intermediario),
        _ => Err("Não foi possível entender o estado do serviço devolvido pelo sc.exe.".into()),
    }
}

/// O serviço estava em execução (só `Rodando`: em dúvida, não é iniciado de volta)
pub fn estava_rodando(estado: EstadoServico) -> bool {
    estado == EstadoServico::Rodando
}

/// Depois de gravar o `Start`: para o que está rodando. Já parado ou ausente = nada a fazer (ok).
/// Falha de parada NÃO desfaz o `Start`: quem chama só segue para o próximo e a tela relata
pub fn parar_se_rodando(sv: &dyn ServicosWindows, nome: &str) -> Result<(), String> {
    if !servico_da_lista(nome) {
        return Err(format!("{nome} não está na lista fechada."));
    }
    match sv.estado(nome)? {
        EstadoServico::Parado | EstadoServico::Ausente => Ok(()),
        _ => sv.parar(nome),
    }
}

/// No Desfazer, depois de restaurar o `Start`: inicia o que rodava antes e hoje não roda
pub fn iniciar_se_parado(sv: &dyn ServicosWindows, nome: &str) -> Result<(), String> {
    if !servico_da_lista(nome) {
        return Err(format!("{nome} não está na lista fechada."));
    }
    match sv.estado(nome)? {
        EstadoServico::Rodando | EstadoServico::Ausente => Ok(()),
        _ => sv.iniciar(nome),
    }
}

/// O que a releitura confirmou depois do Aplicar, para um item
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParadaConferida {
    /// Algum serviço rodava e agora todos estão STOPPED (ou ausentes)
    ParadoAgora,
    /// Nenhum rodava: não havia o que parar
    JaParado,
    /// Algum serviço não está STOPPED (ou não deu para ler): vale após reiniciar; traz os nomes
    NaoParou(Vec<String>),
}

/// `servicos` = (nome, rodava quando o app desligou, situação lida agora)
pub fn conferir_parada(servicos: &[(String, bool, Result<EstadoServico, String>)]) -> ParadaConferida {
    let nao_pararam: Vec<String> = servicos
        .iter()
        .filter(|(_, _, agora)| !matches!(agora, Ok(EstadoServico::Parado | EstadoServico::Ausente)))
        .map(|(nome, _, _)| nome.clone())
        .collect();
    if !nao_pararam.is_empty() {
        ParadaConferida::NaoParou(nao_pararam)
    } else if servicos.iter().any(|(_, rodava, _)| *rodava) {
        ParadaConferida::ParadoAgora
    } else {
        ParadaConferida::JaParado
    }
}

/// O que a releitura confirmou depois do Desfazer, para um item
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InicioConferido {
    /// Algum serviço rodava antes e agora todos estão rodando
    Reiniciado,
    /// Nenhum rodava antes: nada foi iniciado
    NadaAIniciar,
    /// Algum que rodava antes não está rodando: o `Start` foi restaurado mesmo assim; traz os nomes
    NaoIniciou(Vec<String>),
}

/// `servicos` = (nome, rodava antes de aplicar, situação lida agora)
pub fn conferir_inicio(servicos: &[(String, bool, Result<EstadoServico, String>)]) -> InicioConferido {
    let devia: Vec<&(String, bool, Result<EstadoServico, String>)> = servicos.iter().filter(|(_, rodava, _)| *rodava).collect();
    if devia.is_empty() {
        return InicioConferido::NadaAIniciar;
    }
    let nao: Vec<String> = devia.iter().filter(|(_, _, agora)| !matches!(agora, Ok(EstadoServico::Rodando | EstadoServico::Ausente))).map(|(n, _, _)| n.clone()).collect();
    if nao.is_empty() { InicioConferido::Reiniciado } else { InicioConferido::NaoIniciou(nao) }
}

#[cfg(test)]
pub mod teste {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    /// Serviços simulados: o estado de cada um e o que o Windows recusa. Guarda as chamadas feitas
    #[derive(Default)]
    pub struct ServicosFalsos {
        pub estados: Mutex<HashMap<String, EstadoServico>>,
        pub nao_para: Mutex<HashSet<String>>,
        pub nao_inicia: Mutex<HashSet<String>>,
        pub chamadas: Mutex<Vec<String>>,
    }

    impl ServicosFalsos {
        pub fn definir(&self, nome: &str, e: EstadoServico) {
            self.estados.lock().unwrap().insert(nome.to_string(), e);
        }
        pub fn estado_de(&self, nome: &str) -> Option<EstadoServico> {
            self.estados.lock().unwrap().get(nome).copied()
        }
        pub fn chamadas(&self) -> Vec<String> {
            self.chamadas.lock().unwrap().clone()
        }
    }

    impl ServicosWindows for ServicosFalsos {
        fn estado(&self, nome: &str) -> Result<EstadoServico, String> {
            Ok(self.estado_de(nome).unwrap_or(EstadoServico::Ausente))
        }
        fn parar(&self, nome: &str) -> Result<(), String> {
            self.chamadas.lock().unwrap().push(format!("parar {nome}"));
            if self.nao_para.lock().unwrap().contains(nome) {
                return Err(format!("{nome} não parou"));
            }
            self.definir(nome, EstadoServico::Parado);
            Ok(())
        }
        fn iniciar(&self, nome: &str) -> Result<(), String> {
            self.chamadas.lock().unwrap().push(format!("iniciar {nome}"));
            if self.nao_inicia.lock().unwrap().contains(nome) {
                return Err(format!("{nome} não iniciou"));
            }
            self.definir(nome, EstadoServico::Rodando);
            Ok(())
        }
    }

    #[test]
    fn consulta_do_sc_vira_estado() {
        let saida = |n: &str, rotulo: &str| format!("SERVICE_NAME: Fax\n        TYPE               : 10  WIN32_OWN_PROCESS\n        {rotulo}              : {n}\n        WIN32_EXIT_CODE    : 0  (0x0)\n");
        assert_eq!(interpretar_consulta(&saida("1  STOPPED", "STATE"), Some(0)), Ok(EstadoServico::Parado));
        assert_eq!(interpretar_consulta(&saida("4  RUNNING", "STATE"), Some(0)), Ok(EstadoServico::Rodando));
        assert_eq!(interpretar_consulta(&saida("4  RUNNING", "ESTADO"), Some(0)), Ok(EstadoServico::Rodando));
        assert_eq!(interpretar_consulta(&saida("3  STOP_PENDING", "STATE"), Some(0)), Ok(EstadoServico::Intermediario));
        // Rótulo desconhecido: cai na terceira linha
        assert_eq!(interpretar_consulta(&saida("1  STOPPED", "ZUSTAND"), Some(0)), Ok(EstadoServico::Parado));
        assert_eq!(interpretar_consulta("[SC] EnumQueryServicesStatus:OpenService FAILED 1060:", Some(1060)), Ok(EstadoServico::Ausente));
    }

    #[test]
    fn consulta_ilegivel_e_erro_e_nao_palpite() {
        assert!(interpretar_consulta("", Some(0)).is_err());
        assert!(interpretar_consulta("SERVICE_NAME: Fax\nTYPE : 10\nSTATE : x", Some(0)).is_err());
        assert!(interpretar_consulta("SERVICE_NAME: Fax\nTYPE : 10\nSTATE : 9  OUTRO", Some(0)).is_err());
    }

    #[test]
    fn para_so_o_que_roda_e_recusa_nome_fora_da_lista() {
        let sv = ServicosFalsos::default();
        sv.definir("Fax", EstadoServico::Rodando);
        sv.definir("DiagTrack", EstadoServico::Parado);
        assert_eq!(parar_se_rodando(&sv, "Fax"), Ok(()));
        assert_eq!(parar_se_rodando(&sv, "DiagTrack"), Ok(()));
        assert_eq!(parar_se_rodando(&sv, "RetailDemo"), Ok(()), "ausente: nada a fazer");
        assert_eq!(sv.chamadas(), vec!["parar Fax"], "o já parado não recebe sc stop");
        assert!(parar_se_rodando(&sv, "WinDefend").is_err());
        assert!(iniciar_se_parado(&sv, "WinDefend").is_err());
        assert_eq!(sv.chamadas().len(), 1, "fora da lista nem chega ao sc.exe");
    }

    #[test]
    fn inicia_so_o_que_nao_roda() {
        let sv = ServicosFalsos::default();
        sv.definir("Fax", EstadoServico::Parado);
        sv.definir("DiagTrack", EstadoServico::Rodando);
        iniciar_se_parado(&sv, "Fax").unwrap();
        iniciar_se_parado(&sv, "DiagTrack").unwrap();
        assert_eq!(sv.chamadas(), vec!["iniciar Fax"]);
    }

    fn lido(nome: &str, rodava: bool, e: EstadoServico) -> (String, bool, Result<EstadoServico, String>) {
        (nome.into(), rodava, Ok(e))
    }

    #[test]
    fn conferir_parada_so_diz_parado_se_leu_stopped() {
        use EstadoServico::*;
        assert_eq!(conferir_parada(&[lido("A", true, Parado), lido("B", false, Ausente)]), ParadaConferida::ParadoAgora);
        assert_eq!(conferir_parada(&[lido("A", false, Parado)]), ParadaConferida::JaParado);
        assert_eq!(conferir_parada(&[lido("A", true, Parado), lido("B", true, Rodando)]), ParadaConferida::NaoParou(vec!["B".into()]));
        assert_eq!(conferir_parada(&[lido("A", true, Intermediario)]), ParadaConferida::NaoParou(vec!["A".into()]));
        assert_eq!(conferir_parada(&[("A".into(), true, Err("sem leitura".into()))]), ParadaConferida::NaoParou(vec!["A".into()]));
    }

    #[test]
    fn conferir_inicio_so_cobra_quem_rodava() {
        use EstadoServico::*;
        assert_eq!(conferir_inicio(&[lido("A", true, Rodando), lido("B", false, Parado)]), InicioConferido::Reiniciado);
        assert_eq!(conferir_inicio(&[lido("A", false, Parado)]), InicioConferido::NadaAIniciar);
        assert_eq!(conferir_inicio(&[lido("A", true, Parado), lido("B", true, Rodando)]), InicioConferido::NaoIniciou(vec!["A".into()]));
    }
}
