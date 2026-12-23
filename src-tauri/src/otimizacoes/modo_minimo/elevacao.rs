//! Processo elevado do Modo mínimo (RN24d, RN27, D-035, D-080). O programa se reabre pelo PowerShell
//! com `--modo-minimo-elevado` e 4 argumentos de lista fechada: ação, ids dos itens, valores
//! anteriores (só no Desfazer) e id do plano. Nenhum nome de serviço, caminho ou valor livre
//! atravessa a linha de comando: o nome vem da `Definicao` do item e cada valor é conferido contra
//! o máximo. Muda SÓ o `Start` do serviço (e, no Desfazer, o `DelayedAutoStart`); não para o
//! serviço e não usa `sc.exe`. Quem decide se deu certo é o processo normal, relendo o registro.

// O pedido por PowerShell só é montado no Windows; nos outros sistemas as peças ficam só nos testes
#![cfg_attr(not(windows), allow(dead_code))]

use super::itens::{self, DELAYED_MAXIMO, ItemMinimo, START_DESATIVADO, START_MAXIMO, caminho_servico};
use crate::otimizacoes::avancado::elevacao::{ResultadoElevacao, id_valido};
use crate::otimizacoes::avancado::itens::{Acao, RegistroMaquina};

/// Primeiro argumento que faz o programa se comportar como processo elevado do Modo mínimo
pub const MARCA_ELEVADO: &str = "--modo-minimo-elevado";

/// Valor anterior de um serviço na linha de comando: `Start` e, se existia, `DelayedAutoStart`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Valor {
    pub start: u32,
    pub delayed: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoMinimo {
    pub acao: Acao,
    /// Sem repetição, na ordem canônica
    pub itens: Vec<ItemMinimo>,
    /// Só no Desfazer: um por serviço dos itens (na ordem deles); `None` = não mexer
    pub anteriores: Option<Vec<Option<Valor>>>,
    pub id: String,
}

fn canonicos(itens: &[ItemMinimo]) -> Result<Vec<ItemMinimo>, String> {
    let lista: Vec<ItemMinimo> = ItemMinimo::TODOS.into_iter().filter(|i| itens.contains(i)).collect();
    if lista.is_empty() {
        return Err("Nenhum item no pedido.".into());
    }
    if lista.len() != itens.len() {
        return Err("Item repetido no pedido.".into());
    }
    Ok(lista)
}

fn total_servicos(itens: &[ItemMinimo]) -> usize {
    itens.iter().map(|i| itens::definicao(*i).servicos.len()).sum()
}

fn valor_valido(v: &Valor) -> bool {
    v.start <= START_MAXIMO && v.delayed.is_none_or(|d| d <= DELAYED_MAXIMO)
}

impl PedidoMinimo {
    pub fn aplicar(itens: &[ItemMinimo], id: &str) -> Result<Self, String> {
        if !id_valido(id) {
            return Err("Identificador de plano inválido.".into());
        }
        Ok(PedidoMinimo { acao: Acao::Aplicar, itens: canonicos(itens)?, anteriores: None, id: id.to_string() })
    }

    pub fn desfazer(itens: &[ItemMinimo], anteriores: Vec<Option<Valor>>, id: &str) -> Result<Self, String> {
        if !id_valido(id) {
            return Err("Identificador de plano inválido.".into());
        }
        let itens = canonicos(itens)?;
        if anteriores.len() != total_servicos(&itens) {
            return Err("A quantidade de valores não combina com os itens.".into());
        }
        if !anteriores.iter().flatten().all(valor_valido) {
            return Err("Há um valor anterior fora do esperado; o app não mexe nele.".into());
        }
        Ok(PedidoMinimo { acao: Acao::Desfazer, itens, anteriores: Some(anteriores), id: id.to_string() })
    }

    /// `--modo-minimo-elevado <acao> <itens> <valores> <id>`. `valores` é `-` no Aplicar ou uma lista
    /// como `3,-,2d1` (`-` = não mexer; `2d1` = Start 2 e DelayedAutoStart 1)
    pub fn argumentos(&self) -> Vec<String> {
        let itens = self.itens.iter().map(|i| i.texto()).collect::<Vec<_>>().join(",");
        let valores = match &self.anteriores {
            None => "-".to_string(),
            Some(v) => v
                .iter()
                .map(|x| match x {
                    None => "-".to_string(),
                    Some(Valor { start, delayed: None }) => start.to_string(),
                    Some(Valor { start, delayed: Some(d) }) => format!("{start}d{d}"),
                })
                .collect::<Vec<_>>()
                .join(","),
        };
        vec![MARCA_ELEVADO.into(), self.acao.texto().into(), itens, valores, self.id.clone()]
    }

    /// Lê e valida os 4 argumentos depois da marca; qualquer coisa fora do formato é recusada
    pub fn de_argumentos(args: &[String]) -> Result<Self, String> {
        let [acao, itens, valores, id] = args else { return Err("Quantidade de argumentos inválida.".into()) };
        let acao = Acao::de_texto(acao).ok_or("Ação desconhecida.")?;
        let itens = itens.split(',').map(|t| ItemMinimo::de_texto(t).ok_or("Item desconhecido.")).collect::<Result<Vec<_>, _>>()?;
        match acao {
            Acao::Aplicar => {
                if valores != "-" {
                    return Err("Aplicar não recebe valores.".into());
                }
                PedidoMinimo::aplicar(&itens, id)
            }
            Acao::Desfazer => {
                let anteriores = valores.split(',').map(ler_valor).collect::<Result<Vec<_>, _>>()?;
                PedidoMinimo::desfazer(&itens, anteriores, id)
            }
        }
    }
}

/// Só dígitos: sem sinal, espaço ou prefixo
fn numero(t: &str) -> Result<u32, String> {
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Valor inválido.".into());
    }
    t.parse::<u32>().map_err(|_| "Valor fora do intervalo.".to_string())
}

fn ler_valor(t: &str) -> Result<Option<Valor>, String> {
    if t == "-" {
        return Ok(None);
    }
    match t.split_once('d') {
        Some((s, d)) => Ok(Some(Valor { start: numero(s)?, delayed: Some(numero(d)?) })),
        None => Ok(Some(Valor { start: numero(t)?, delayed: None })),
    }
}

/// Um serviço a escrever: `delayed` `None` = não mexe; `Some(None)` = apaga; `Some(Some(v))` = grava
struct Escrita {
    nome: &'static str,
    start: u32,
    delayed: Option<Option<u32>>,
}

fn ler_atual(reg: &dyn RegistroMaquina, nome: &str) -> Result<Option<(u32, Option<u32>)>, String> {
    let caminho = caminho_servico(nome);
    match reg.ler(&caminho, "Start")? {
        None => Ok(None),
        Some(s) => Ok(Some((s, reg.ler(&caminho, "DelayedAutoStart")?))),
    }
}

fn escrever_um(reg: &dyn RegistroMaquina, e: &Escrita) -> Result<(), String> {
    let caminho = caminho_servico(e.nome);
    reg.escrever(&caminho, "Start", Some(e.start))?;
    if let Some(d) = e.delayed {
        reg.escrever(&caminho, "DelayedAutoStart", d)?;
    }
    Ok(())
}

/// Executa o pedido no processo elevado. Se uma escrita falhar, devolve os serviços que já mexeu
pub fn executar_pedido(reg: &dyn RegistroMaquina, pedido: &PedidoMinimo) -> Result<(), String> {
    let nomes: Vec<&'static str> = pedido.itens.iter().flat_map(|i| itens::definicao(*i).servicos.iter().copied()).collect();
    let escritas: Vec<Escrita> = match (&pedido.acao, &pedido.anteriores) {
        (Acao::Aplicar, None) => {
            let mut v = vec![];
            for nome in nomes {
                // Serviço que não existe nesta edição do Windows: não cria a chave
                let Some((start, delayed)) = ler_atual(reg, nome)? else { continue };
                if start > START_MAXIMO || delayed.is_some_and(|d| d > DELAYED_MAXIMO) {
                    return Err(format!("O valor atual de {nome} está fora do esperado; o app não mexe nele."));
                }
                v.push(Escrita { nome, start: START_DESATIVADO, delayed: None });
            }
            v
        }
        (Acao::Desfazer, Some(anteriores)) if anteriores.len() == nomes.len() && anteriores.iter().flatten().all(valor_valido) => {
            let mut v = vec![];
            for (nome, a) in nomes.into_iter().zip(anteriores) {
                let Some(a) = a else { continue };
                if ler_atual(reg, nome)?.is_none() {
                    return Err(format!("O serviço {nome} não existe mais."));
                }
                v.push(Escrita { nome, start: a.start, delayed: Some(a.delayed) });
            }
            v
        }
        _ => return Err("Pedido incoerente.".into()),
    };
    // Valor de cada serviço antes de escrever, para devolver se algo falhar no meio
    let mut feitos: Vec<Escrita> = vec![];
    for e in &escritas {
        let antes = ler_atual(reg, e.nome)?.ok_or_else(|| format!("O serviço {} não existe mais.", e.nome))?;
        let desfazer_este = Escrita { nome: e.nome, start: antes.0, delayed: Some(antes.1) };
        if let Err(erro) = escrever_um(reg, e) {
            let _ = escrever_um(reg, &desfazer_este);
            for f in feitos.iter().rev() {
                let _ = escrever_um(reg, f);
            }
            return Err(format!("Não foi possível escrever {}: {erro}", e.nome));
        }
        feitos.push(desfazer_este);
    }
    Ok(())
}

/// Chamado no começo de `run()`: se o programa foi aberto como processo elevado do Modo mínimo,
/// executa o pedido e devolve o código de saída (0 = escreveu, 1 = falhou, 2 = pedido inválido)
pub fn tratar_se_elevado(args: &[String], reg: &dyn RegistroMaquina) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(MARCA_ELEVADO) {
        return None;
    }
    let pedido = match PedidoMinimo::de_argumentos(&args[2..]) {
        Ok(p) => p,
        Err(_) => return Some(2),
    };
    Some(if executar_pedido(reg, &pedido).is_ok() { 0 } else { 1 })
}

// ---- Quem pede a elevação ----

/// Interface da elevação: no Windows é o PowerShell; nos testes, uma versão falsa
pub trait ElevadorMinimo: Send + Sync {
    fn executar(&self, pedido: &PedidoMinimo) -> ResultadoElevacao;
}

#[cfg(test)]
pub mod teste {
    use super::*;
    use crate::otimizacoes::avancado::itens::teste::RegistroFalso;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Comportamento {
        /// UAC aprovado: o pedido roda de verdade sobre o registro falso
        Aprovado,
        Negado,
        /// UAC aprovado, mas a escrita falha (acesso negado)
        FalhaAoEscrever,
        /// O processo diz que deu certo, mas nada muda no registro
        NaoConfirma,
        NaoAbre,
    }

    pub struct ElevadorFalso {
        pub reg: Arc<RegistroFalso>,
        pub comportamento: Mutex<Comportamento>,
        pub pedidos: Mutex<Vec<PedidoMinimo>>,
    }

    impl ElevadorFalso {
        pub fn novo(reg: Arc<RegistroFalso>, c: Comportamento) -> Self {
            ElevadorFalso { reg, comportamento: Mutex::new(c), pedidos: Mutex::new(vec![]) }
        }
    }

    impl ElevadorMinimo for ElevadorFalso {
        fn executar(&self, pedido: &PedidoMinimo) -> ResultadoElevacao {
            self.pedidos.lock().unwrap().push(pedido.clone());
            match *self.comportamento.lock().unwrap() {
                Comportamento::Aprovado => {
                    // Passa pela linha de comando de verdade: o que o processo elevado receberia
                    let recebido = PedidoMinimo::de_argumentos(&pedido.argumentos()[1..]).unwrap();
                    ResultadoElevacao::Executado { erro: executar_pedido(&*self.reg, &recebido).err() }
                }
                Comportamento::Negado => ResultadoElevacao::Negado,
                Comportamento::FalhaAoEscrever => {
                    *self.reg.falhar_escrita.lock().unwrap() = true;
                    let r = executar_pedido(&*self.reg, pedido);
                    *self.reg.falhar_escrita.lock().unwrap() = false;
                    ResultadoElevacao::Executado { erro: r.err() }
                }
                Comportamento::NaoConfirma => ResultadoElevacao::Executado { erro: None },
                Comportamento::NaoAbre => ResultadoElevacao::NaoIniciou("PowerShell ausente".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otimizacoes::avancado::elevacao::montar_script_de;
    use crate::otimizacoes::avancado::itens::teste::RegistroFalso;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn texto(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn def_start(reg: &RegistroFalso, nome: &str, start: u32, delayed: Option<u32>) {
        reg.definir(&caminho_servico(nome), "Start", start);
        if let Some(d) = delayed {
            reg.definir(&caminho_servico(nome), "DelayedAutoStart", d);
        }
    }

    fn start(reg: &RegistroFalso, nome: &str) -> Option<u32> {
        reg.valor(&caminho_servico(nome), "Start")
    }

    fn delayed(reg: &RegistroFalso, nome: &str) -> Option<u32> {
        reg.valor(&caminho_servico(nome), "DelayedAutoStart")
    }

    #[test]
    fn linha_de_comando_ida_e_volta() {
        let a = PedidoMinimo::aplicar(&[ItemMinimo::DiagTrack, ItemMinimo::Fax], ID).unwrap();
        // Ordem canônica, não a que veio
        assert_eq!(a.argumentos(), vec!["--modo-minimo-elevado", "aplicar", "fax,diag_track", "-", ID]);
        assert_eq!(PedidoMinimo::de_argumentos(&a.argumentos()[1..]).unwrap(), a);
        let d = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::Xbox],
            vec![Some(Valor { start: 2, delayed: Some(1) }), None, Some(Valor { start: 3, delayed: None }), None, None],
            ID,
        )
        .unwrap();
        assert_eq!(d.argumentos()[3], "2d1,-,3,-,-");
        assert_eq!(PedidoMinimo::de_argumentos(&d.argumentos()[1..]).unwrap(), d);
    }

    #[test]
    fn linha_de_comando_recusa_o_que_nao_e_da_lista() {
        let ok = texto(&["aplicar", "fax", "-", ID]);
        assert!(PedidoMinimo::de_argumentos(&ok).is_ok());
        for ruim in [
            texto(&["aplicar", "windefend", "-", ID]),
            texto(&["aplicar", "Spooler", "-", ID]),
            texto(&["aplicar", "fax,fax", "-", ID]),
            texto(&["aplicar", "", "-", ID]),
            texto(&["aplicar", "fax", "4", ID]),
            texto(&["aplicar", "fax", "-", "curto"]),
            texto(&["apagar", "fax", "-", ID]),
            texto(&["aplicar", "fax", "-"]),
            texto(&["desfazer", "fax", "5", ID]),
            texto(&["desfazer", "fax", "2d2", ID]),
            texto(&["desfazer", "fax", "-1", ID]),
            texto(&["desfazer", "fax", "+2", ID]),
            texto(&["desfazer", "fax", "99999999999", ID]),
            texto(&["desfazer", "fax", "3,3", ID]),
            texto(&["desfazer", "fax", "", ID]),
        ] {
            assert!(PedidoMinimo::de_argumentos(&ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn script_do_powershell_aceita_a_linha_de_comando_do_pedido() {
        let d = PedidoMinimo::desfazer(&[ItemMinimo::Xbox], vec![Some(Valor { start: 2, delayed: Some(1) }), None, None, None], ID).unwrap();
        for p in [PedidoMinimo::aplicar(&ItemMinimo::TODOS, ID).unwrap(), d] {
            let s = montar_script_de(MARCA_ELEVADO, "C:\\app.exe", &p.argumentos(), crate::otimizacoes::avancado::elevacao::argumento_seguro).unwrap();
            assert!(s.contains("--modo-minimo-elevado"));
        }
    }

    #[test]
    fn aplicar_muda_so_o_start_e_pula_servico_que_nao_existe() {
        let reg = RegistroFalso::default();
        def_start(&reg, "Fax", 3, None);
        def_start(&reg, "DiagTrack", 2, Some(1));
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax, ItemMinimo::RetailDemo, ItemMinimo::DiagTrack], ID).unwrap();
        executar_pedido(&reg, &p).unwrap();
        assert_eq!((start(&reg, "Fax"), start(&reg, "DiagTrack")), (Some(4), Some(4)));
        assert_eq!(delayed(&reg, "DiagTrack"), Some(1), "o Aplicar não toca no DelayedAutoStart");
        assert_eq!(start(&reg, "RetailDemo"), None, "não cria a chave de um serviço que não existe");
        // Nada fora dos itens pedidos
        assert_eq!(*reg.escritas.lock().unwrap(), 2);
    }

    #[test]
    fn desfazer_restaura_start_e_delayed_inclusive_apagando_o_que_nao_existia() {
        let reg = RegistroFalso::default();
        def_start(&reg, "DiagTrack", 4, Some(1));
        def_start(&reg, "Fax", 4, None);
        let p = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::DiagTrack],
            vec![Some(Valor { start: 3, delayed: None }), Some(Valor { start: 2, delayed: Some(0) })],
            ID,
        )
        .unwrap();
        // Fax tinha Delayed? não: o valor continua inexistente depois; DiagTrack volta a 0
        reg.definir(&caminho_servico("Fax"), "DelayedAutoStart", 1);
        executar_pedido(&reg, &p).unwrap();
        assert_eq!((start(&reg, "Fax"), delayed(&reg, "Fax")), (Some(3), None));
        assert_eq!((start(&reg, "DiagTrack"), delayed(&reg, "DiagTrack")), (Some(2), Some(0)));
    }

    /// Registro que nega a escrita num serviço, para simular a falha no meio
    struct NegaServico {
        dentro: RegistroFalso,
        nega: &'static str,
    }

    impl RegistroMaquina for NegaServico {
        fn ler(&self, c: &str, n: &str) -> Result<Option<u32>, String> {
            self.dentro.ler(c, n)
        }
        fn escrever(&self, c: &str, n: &str, v: Option<u32>) -> Result<(), String> {
            if c.ends_with(self.nega) {
                return Err("acesso negado".into());
            }
            self.dentro.escrever(c, n, v)
        }
    }

    #[test]
    fn falha_no_meio_devolve_o_que_ja_foi_escrito() {
        let reg = NegaServico { dentro: RegistroFalso::default(), nega: "DiagTrack" };
        def_start(&reg.dentro, "Fax", 3, Some(0));
        def_start(&reg.dentro, "DiagTrack", 2, Some(1));
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax, ItemMinimo::DiagTrack], ID).unwrap();
        let erro = executar_pedido(&reg, &p).unwrap_err();
        assert!(erro.contains("DiagTrack"), "{erro}");
        // O Fax já tinha sido desligado e foi devolvido, com o DelayedAutoStart de antes
        assert_eq!((start(&reg.dentro, "Fax"), delayed(&reg.dentro, "Fax")), (Some(3), Some(0)));
        assert_eq!((start(&reg.dentro, "DiagTrack"), delayed(&reg.dentro, "DiagTrack")), (Some(2), Some(1)));
    }

    #[test]
    fn valor_atual_fora_do_esperado_nao_e_tocado() {
        let reg = RegistroFalso::default();
        def_start(&reg, "Fax", 9, None);
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax], ID).unwrap();
        assert!(executar_pedido(&reg, &p).is_err());
        assert_eq!(start(&reg, "Fax"), Some(9));
    }

    #[test]
    fn marca_so_ativa_com_a_marca_exata_e_pedido_ruim_sai_com_2() {
        let reg = RegistroFalso::default();
        assert_eq!(tratar_se_elevado(&texto(&["app.exe"]), &reg), None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", "--avancado-elevado"]), &reg), None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", MARCA_ELEVADO, "aplicar", "fax"]), &reg), Some(2));
        def_start(&reg, "Fax", 3, None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", MARCA_ELEVADO, "aplicar", "fax", "-", ID]), &reg), Some(0));
        assert_eq!(start(&reg, "Fax"), Some(4));
    }
}
