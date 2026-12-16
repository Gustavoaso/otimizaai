//! O processo elevado do DNS (RN24c.2, RN07, D-035). O programa se reabre com `--dns-elevado` e
//! cinco argumentos validados (`PedidoDns`). No Aplicar ele troca o DNS, fica vivo contando 60 s e
//! devolve sozinho o valor anterior se o app não mandar "Manter". O app conversa com ele só por
//! arquivos na pasta temporária: o estado que o processo publica e os sinais "manter" e "voltar".
//! O app não testa a rede (RN08): vale só a contagem e o clique.

// O processo elevado só é montado no Windows; nos outros sistemas as peças ficam só nos testes
#![cfg_attr(not(windows), allow(dead_code))]

use super::interfaces::{AplicadorDns, LeitorDns, Tempo};
use super::regras::{AcaoDns, PedidoDns, SEGUNDOS_CONTAGEM};
use crate::otimizacoes::avancado::elevacao::id_valido;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Por que o DNS voltou ao valor anterior
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotivoVolta {
    /// Passaram os 60 s sem "Manter"
    Tempo,
    VoltarAgora,
}

/// O que o processo elevado publica; quem decide se deu certo é o app, relendo o DNS
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fase", rename_all = "snake_case")]
pub enum EstadoElevado {
    Aplicando,
    /// `ate`: segundos desde 1970 em que a contagem acaba
    Contando { ate: u64 },
    Mantido,
    Devolvido { motivo: MotivoVolta },
    /// Desfazer terminou
    Restaurado,
    Falhou { erro: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sinal {
    Manter,
    Voltar,
}

/// Arquivos da sessão na pasta temporária. O id (32 hexadecimais, aleatório) dá o nome
pub struct Canal {
    pasta: PathBuf,
}

impl Canal {
    pub fn do_sistema() -> Self {
        Canal { pasta: std::env::temp_dir() }
    }

    #[cfg(test)]
    pub fn em(pasta: PathBuf) -> Self {
        Canal { pasta }
    }

    fn caminho(&self, id: &str, extensao: &str) -> Option<PathBuf> {
        id_valido(id).then(|| self.pasta.join(format!("otimizaai-dns-{id}.{extensao}")))
    }

    /// Escreve num arquivo novo e troca de nome: se alguém plantou um atalho no lugar do
    /// temporário, a escrita falha em vez de seguir o atalho (o processo roda como administrador)
    pub fn gravar_estado(&self, id: &str, estado: &EstadoElevado) {
        let (Some(final_), Some(temp)) = (self.caminho(id, "estado.json"), self.caminho(id, "estado.tmp")) else { return };
        let Ok(json) = serde_json::to_string(estado) else { return };
        let _ = std::fs::remove_file(&temp);
        let escreveu = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).and_then(|mut f| std::io::Write::write_all(&mut f, json.as_bytes()));
        if escreveu.is_ok() {
            let _ = std::fs::rename(&temp, &final_);
        }
    }

    /// `None` = ainda não há estado legível
    pub fn ler_estado(&self, id: &str) -> Option<EstadoElevado> {
        let texto = std::fs::read_to_string(self.caminho(id, "estado.json")?).ok()?;
        serde_json::from_str(&texto).ok()
    }

    pub fn sinalizar(&self, id: &str, sinal: Sinal) -> Result<(), String> {
        let extensao = match sinal {
            Sinal::Manter => "manter",
            Sinal::Voltar => "voltar",
        };
        let caminho = self.caminho(id, extensao).ok_or("Identificador de sessão inválido.")?;
        std::fs::write(caminho, b"1").map_err(|e| format!("Não foi possível avisar o processo de administrador: {e}"))
    }

    /// "Voltar" vence "Manter": na dúvida, o DNS volta ao valor anterior
    pub fn sinal(&self, id: &str) -> Option<Sinal> {
        if self.caminho(id, "voltar")?.exists() {
            Some(Sinal::Voltar)
        } else if self.caminho(id, "manter")?.exists() {
            Some(Sinal::Manter)
        } else {
            None
        }
    }

    pub fn limpar(&self, id: &str) {
        for extensao in ["estado.json", "estado.tmp", "manter", "voltar"] {
            if let Some(c) = self.caminho(id, extensao) {
                let _ = std::fs::remove_file(c);
            }
        }
    }
}

/// PREMISSA: a pausa entre conferências dos sinais; 250 ms deixa "Manter" e "Voltar agora" ágeis
const PASSO_MS: u64 = 250;
const TENTATIVAS_DEVOLVER: u32 = 3;

/// Devolve o valor anterior, com algumas tentativas: é o passo que protege o usuário
fn devolver(aplicador: &dyn AplicadorDns, tempo: &dyn Tempo, indice: u32, anterior: &super::regras::ConfigDns) -> Result<(), String> {
    let mut ultimo = String::new();
    for tentativa in 0..TENTATIVAS_DEVOLVER {
        match aplicador.definir(indice, anterior) {
            Ok(()) => return Ok(()),
            Err(e) => ultimo = e,
        }
        if tentativa + 1 < TENTATIVAS_DEVOLVER {
            tempo.dormir_ms(1000);
        }
    }
    Err(format!("Não foi possível devolver o DNS anterior: {ultimo}"))
}

/// Executa o pedido. Confere de novo, no processo elevado, que o adaptador é um dos elegíveis e que o
/// DNS ainda é o que o app leu: nada que a tela mandou é aceito sem esta conferência
pub fn executar_pedido(pedido: &PedidoDns, leitor: &dyn LeitorDns, aplicador: &dyn AplicadorDns, canal: &Canal, tempo: &dyn Tempo) -> Result<(), String> {
    let adaptadores = leitor.adaptadores().map_err(|e| format!("Não foi possível ler os adaptadores: {e}"))?;
    let adaptador = adaptadores.iter().find(|a| a.guid == pedido.guid).ok_or("O adaptador não existe ou não está elegível. Nada foi alterado.")?;
    let atual = adaptador.atual.clone().map_err(|e| format!("Não foi possível ler o DNS atual: {e}. Nada foi alterado."))?;
    let id = &pedido.id;

    match pedido.acao {
        AcaoDns::Desfazer => {
            if atual != pedido.anterior {
                aplicador.definir(adaptador.indice, &pedido.anterior).map_err(|e| format!("Não foi possível restaurar o DNS: {e}"))?;
            }
            canal.gravar_estado(id, &EstadoElevado::Restaurado);
            Ok(())
        }
        AcaoDns::Aplicar => {
            let novo = pedido.novo.ok_or("Pedido incoerente.")?.config();
            if atual != pedido.anterior {
                return Err("O DNS mudou depois da leitura do app. Nada foi alterado.".into());
            }
            canal.gravar_estado(id, &EstadoElevado::Aplicando);
            if let Err(e) = aplicador.definir(adaptador.indice, &novo) {
                // Pode ter mudado em parte: tenta devolver antes de desistir
                let _ = devolver(aplicador, tempo, adaptador.indice, &atual);
                return Err(format!("Não foi possível trocar o DNS: {e}"));
            }
            let comeco = tempo.agora_ms();
            canal.gravar_estado(id, &EstadoElevado::Contando { ate: comeco / 1000 + SEGUNDOS_CONTAGEM });
            let fim = comeco + SEGUNDOS_CONTAGEM * 1000;
            loop {
                let motivo = match canal.sinal(id) {
                    Some(Sinal::Manter) => {
                        canal.gravar_estado(id, &EstadoElevado::Mantido);
                        return Ok(());
                    }
                    Some(Sinal::Voltar) => MotivoVolta::VoltarAgora,
                    None if tempo.agora_ms() >= fim => MotivoVolta::Tempo,
                    None => {
                        tempo.dormir_ms(PASSO_MS);
                        continue;
                    }
                };
                devolver(aplicador, tempo, adaptador.indice, &atual)?;
                canal.gravar_estado(id, &EstadoElevado::Devolvido { motivo });
                return Ok(());
            }
        }
    }
}

/// Chamado no começo de `run()`: se o programa foi aberto como processo elevado do DNS, executa o
/// pedido e devolve o código de saída (o programa então sai sem abrir janela). Senão, `None`
pub fn tratar_se_elevado(args: &[String], leitor: &dyn LeitorDns, aplicador: &dyn AplicadorDns, canal: &Canal, tempo: &dyn Tempo) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(super::regras::MARCA_DNS) {
        return None;
    }
    let pedido = match PedidoDns::de_argumentos(&args[2..]) {
        Ok(p) => p,
        Err(_) => return Some(2),
    };
    Some(match executar_pedido(&pedido, leitor, aplicador, canal, tempo) {
        Ok(()) => 0,
        Err(erro) => {
            canal.gravar_estado(&pedido.id, &EstadoElevado::Falhou { erro });
            1
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::interfaces::teste::{DnsFalso, GUID, OUTRO, TempoFalso, adaptador, pasta};
    use super::super::regras::{ConfigDns, Servidor};
    use super::*;
    use std::sync::Arc;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn cenario(atual: ConfigDns) -> (Arc<DnsFalso>, Canal, Arc<TempoFalso>) {
        let dns = Arc::new(DnsFalso::novo(vec![adaptador(GUID, 12, atual), adaptador(OUTRO, 5, ConfigDns::Automatico)]));
        (dns, Canal::em(pasta()), Arc::new(TempoFalso::novo()))
    }

    fn aplicar(servidor: Servidor, anterior: ConfigDns) -> PedidoDns {
        PedidoDns::aplicar(GUID, servidor, anterior, ID).unwrap()
    }

    #[test]
    fn sem_manter_o_dns_volta_sozinho_depois_de_60_s() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        // Observa o DNS durante a contagem: está no valor novo até quase o fim
        let visto = Arc::new(std::sync::Mutex::new(vec![]));
        {
            let (dns, visto) = (dns.clone(), visto.clone());
            let inicio = *tempo.ms.lock().unwrap();
            *tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
                visto.lock().unwrap().push(((agora - inicio) / 1000, dns.config_de(GUID)));
            }));
        }
        executar_pedido(&aplicar(Servidor::Cloudflare, ConfigDns::Automatico), &*dns, &*dns, &canal, &*tempo).unwrap();
        let visto = visto.lock().unwrap();
        assert!(visto.iter().any(|(s, c)| *s == 30 && *c == Servidor::Cloudflare.config()), "aos 30 s ainda está no valor novo");
        assert!(visto.iter().all(|(s, c)| *s >= 60 || *c == Servidor::Cloudflare.config()), "só volta ao fim dos 60 s");
        assert_eq!(dns.config_de(GUID), ConfigDns::Automatico, "voltou sozinho");
        assert_eq!(canal.ler_estado(ID), Some(EstadoElevado::Devolvido { motivo: MotivoVolta::Tempo }));
        let escritas = dns.escritas.lock().unwrap();
        assert_eq!(escritas.len(), 2);
        assert!(escritas.iter().all(|(i, _)| *i == 12), "só o adaptador pedido muda");
    }

    #[test]
    fn contagem_publica_quando_acaba() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        let inicio = *tempo.ms.lock().unwrap() / 1000;
        let (c2, i2) = (Canal::em(canal.pasta.clone()), ID.to_string());
        let ate = Arc::new(std::sync::Mutex::new(None));
        let a2 = ate.clone();
        *tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |_| {
            if let Some(EstadoElevado::Contando { ate }) = c2.ler_estado(&i2) {
                *a2.lock().unwrap() = Some(ate);
            }
        }));
        executar_pedido(&aplicar(Servidor::Google, ConfigDns::Automatico), &*dns, &*dns, &canal, &*tempo).unwrap();
        assert_eq!(*ate.lock().unwrap(), Some(inicio + 60));
    }

    #[test]
    fn manter_deixa_o_valor_novo_e_encerra_a_contagem() {
        let (dns, canal, tempo) = cenario(ConfigDns::Manual(vec!["192.168.0.1".parse().unwrap()]));
        let c2 = Canal::em(canal.pasta.clone());
        let inicio = *tempo.ms.lock().unwrap();
        *tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
            if agora - inicio >= 10_000 {
                c2.sinalizar(ID, Sinal::Manter).unwrap();
            }
        }));
        executar_pedido(&aplicar(Servidor::Cloudflare, ConfigDns::Manual(vec!["192.168.0.1".parse().unwrap()])), &*dns, &*dns, &canal, &*tempo).unwrap();
        assert_eq!(dns.config_de(GUID), Servidor::Cloudflare.config());
        assert_eq!(canal.ler_estado(ID), Some(EstadoElevado::Mantido));
        assert!(*tempo.ms.lock().unwrap() - inicio < 15_000, "parou de contar ao receber Manter");
    }

    #[test]
    fn voltar_agora_devolve_o_manual_anterior_antes_dos_60_s() {
        let manual = ConfigDns::Manual(vec!["192.168.0.1".parse().unwrap()]);
        let (dns, canal, tempo) = cenario(manual.clone());
        let c2 = Canal::em(canal.pasta.clone());
        let inicio = *tempo.ms.lock().unwrap();
        *tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
            if agora - inicio >= 5_000 {
                c2.sinalizar(ID, Sinal::Voltar).unwrap();
            }
        }));
        executar_pedido(&aplicar(Servidor::Google, manual.clone()), &*dns, &*dns, &canal, &*tempo).unwrap();
        assert_eq!(dns.config_de(GUID), manual, "voltou ao endereço manual, não ao Automático");
        assert_eq!(canal.ler_estado(ID), Some(EstadoElevado::Devolvido { motivo: MotivoVolta::VoltarAgora }));
        assert!(*tempo.ms.lock().unwrap() - inicio < 10_000);
    }

    #[test]
    fn voltar_vence_manter_se_os_dois_sinais_existem() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        canal.sinalizar(ID, Sinal::Manter).unwrap();
        canal.sinalizar(ID, Sinal::Voltar).unwrap();
        executar_pedido(&aplicar(Servidor::Google, ConfigDns::Automatico), &*dns, &*dns, &canal, &*tempo).unwrap();
        assert_eq!(dns.config_de(GUID), ConfigDns::Automatico);
    }

    #[test]
    fn adaptador_fora_da_lista_ou_dns_que_mudou_nada_altera() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        let estranho = PedidoDns::aplicar("99999999-9999-9999-9999-999999999999", Servidor::Google, ConfigDns::Automatico, ID).unwrap();
        assert!(executar_pedido(&estranho, &*dns, &*dns, &canal, &*tempo).is_err());
        // O app leu "manual", mas o DNS agora é Automático: o valor guardado não vale mais
        let desatualizado = aplicar(Servidor::Google, ConfigDns::Manual(vec!["192.168.0.1".parse().unwrap()]));
        let e = executar_pedido(&desatualizado, &*dns, &*dns, &canal, &*tempo).unwrap_err();
        assert!(e.contains("Nada foi alterado"), "{e}");
        assert!(dns.escritas.lock().unwrap().is_empty());
    }

    #[test]
    fn adaptador_com_valor_que_nao_cabe_nao_e_alterado() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        dns.adaptadores.lock().unwrap()[0].atual = Err("IPv6".into());
        assert!(executar_pedido(&aplicar(Servidor::Google, ConfigDns::Automatico), &*dns, &*dns, &canal, &*tempo).is_err());
        assert!(dns.escritas.lock().unwrap().is_empty());
    }

    #[test]
    fn falha_ao_gravar_nao_inicia_contagem() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        *dns.escrita_falha.lock().unwrap() = Some("acesso negado".into());
        let e = executar_pedido(&aplicar(Servidor::Google, ConfigDns::Automatico), &*dns, &*dns, &canal, &*tempo).unwrap_err();
        assert!(e.contains("acesso negado"), "{e}");
        assert!(!matches!(canal.ler_estado(ID), Some(EstadoElevado::Contando { .. })));
        assert_eq!(dns.config_de(GUID), ConfigDns::Automatico);
    }

    #[test]
    fn se_nao_conseguir_devolver_diz_que_falhou_depois_de_tentar_mais_de_uma_vez() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        let dns2 = dns.clone();
        let inicio = *tempo.ms.lock().unwrap();
        *tempo.ao_dormir.lock().unwrap() = Some(Box::new(move |agora| {
            // Perto do fim, o Windows passa a recusar a escrita
            if agora - inicio >= 59_000 {
                *dns2.escrita_falha.lock().unwrap() = Some("recusado".into());
            }
        }));
        let e = executar_pedido(&aplicar(Servidor::Google, ConfigDns::Automatico), &*dns, &*dns, &canal, &*tempo).unwrap_err();
        assert!(e.contains("devolver o DNS anterior") && e.contains("recusado"), "{e}");
        assert_eq!(dns.config_de(GUID), Servidor::Google.config(), "ficou no valor novo: a tela mostra Pendente com Desfazer");
    }

    #[test]
    fn desfazer_restaura_sem_contagem_e_pula_se_ja_esta_no_valor() {
        let (dns, canal, tempo) = cenario(Servidor::Cloudflare.config());
        let pedido = PedidoDns::desfazer(GUID, ConfigDns::Automatico, ID).unwrap();
        executar_pedido(&pedido, &*dns, &*dns, &canal, &*tempo).unwrap();
        assert_eq!(dns.config_de(GUID), ConfigDns::Automatico);
        assert_eq!(canal.ler_estado(ID), Some(EstadoElevado::Restaurado));
        assert_eq!(*tempo.ms.lock().unwrap(), 1_800_000_000_000, "não contou nada");
        executar_pedido(&pedido, &*dns, &*dns, &canal, &*tempo).unwrap();
        assert_eq!(dns.escritas.lock().unwrap().len(), 1, "já estava no valor: não escreve de novo");
    }

    #[test]
    fn processo_elevado_recusa_argumento_ruim_e_publica_a_falha() {
        let (dns, canal, tempo) = cenario(ConfigDns::Automatico);
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(tratar_se_elevado(&t(&["app"]), &*dns, &*dns, &canal, &*tempo), None);
        assert_eq!(tratar_se_elevado(&t(&["app", "--outra"]), &*dns, &*dns, &canal, &*tempo), None);
        assert_eq!(tratar_se_elevado(&t(&["app", "--dns-elevado", "aplicar", GUID, "quad9", "auto", ID]), &*dns, &*dns, &canal, &*tempo), Some(2));
        assert!(dns.escritas.lock().unwrap().is_empty());
        let args = t(&["app", "--dns-elevado", "aplicar", "99999999-9999-9999-9999-999999999999", "google", "auto", ID]);
        assert_eq!(tratar_se_elevado(&args, &*dns, &*dns, &canal, &*tempo), Some(1));
        assert!(matches!(canal.ler_estado(ID), Some(EstadoElevado::Falhou { .. })));
        let ok = t(&["app", "--dns-elevado", "desfazer", GUID, "-", "auto", ID]);
        assert_eq!(tratar_se_elevado(&ok, &*dns, &*dns, &canal, &*tempo), Some(0));
    }

    #[test]
    fn canal_so_aceita_id_no_formato_e_limpa_os_arquivos() {
        let canal = Canal::em(pasta());
        assert!(canal.sinalizar("../fora", Sinal::Manter).is_err());
        assert_eq!(canal.sinal("../fora"), None);
        assert_eq!(canal.ler_estado("nao-e-id"), None);
        canal.gravar_estado(ID, &EstadoElevado::Mantido);
        canal.sinalizar(ID, Sinal::Manter).unwrap();
        assert_eq!(canal.ler_estado(ID), Some(EstadoElevado::Mantido));
        assert_eq!(canal.sinal(ID), Some(Sinal::Manter));
        canal.limpar(ID);
        assert_eq!(canal.ler_estado(ID), None);
        assert_eq!(canal.sinal(ID), None);
    }

    #[test]
    fn estado_ilegivel_nao_quebra() {
        let canal = Canal::em(pasta());
        std::fs::write(canal.caminho(ID, "estado.json").unwrap(), "{pela metade").unwrap();
        assert_eq!(canal.ler_estado(ID), None);
    }
}
