//! Processo elevado do Modo mínimo (RN24d, RN27, D-035, D-080, D-082). O programa se reabre pelo
//! PowerShell com `--modo-minimo-elevado` e 4 argumentos de lista fechada (ação, ids dos itens,
//! valores anteriores só no Desfazer, id do plano), mais 2 quando o pedido junta serviços no mesmo
//! `svchost.exe` (ids dos itens a juntar e, no Desfazer, os valores anteriores). Nenhum nome de
//! serviço, caminho ou valor livre atravessa a linha de comando: o nome vem da `Definicao` do item e
//! cada valor é conferido contra o máximo. Muda SÓ o `Start` do serviço (no Desfazer, também o
//! `DelayedAutoStart`) e o `SvcHostSplitDisable`. Depois de gravar tudo (D-085), no Aplicar para com
//! `sc stop` o serviço que roda e, no Desfazer, inicia com `sc start` o que rodava antes de aplicar
//! (`rodava` no valor anterior); falha aí NÃO desfaz o que já foi gravado e não muda o código de
//! saída. Quem decide se deu certo é o processo normal, relendo o registro e o estado do serviço.

// O pedido por PowerShell só é montado no Windows; nos outros sistemas as peças ficam só nos testes
#![cfg_attr(not(windows), allow(dead_code))]

use super::itens::{self, DELAYED_MAXIMO, ItemMinimo, SPLIT_JUNTAR, SPLIT_MAXIMO, SPLIT_NOME, START_DESATIVADO, START_MAXIMO, caminho_servico};
use super::servicos::{ServicosWindows, iniciar_se_parado, parar_se_rodando};
use crate::otimizacoes::avancado::elevacao::{ResultadoElevacao, id_valido};
use crate::otimizacoes::avancado::itens::{Acao, RegistroMaquina};

/// Primeiro argumento que faz o programa se comportar como processo elevado do Modo mínimo
pub const MARCA_ELEVADO: &str = "--modo-minimo-elevado";

/// Valor anterior de um serviço na linha de comando: `Start` e, se existia, `DelayedAutoStart`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Valor {
    pub start: u32,
    pub delayed: Option<u32>,
    /// O serviço rodava antes de o app desligar: o Desfazer o inicia depois de restaurar o `Start`
    pub rodava: bool,
}

/// Juntar no mesmo `svchost.exe` (RN24d.6): itens cujos serviços ligados recebem `SvcHostSplitDisable`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Juntar {
    /// Sem repetição, na ordem canônica; no Aplicar, nunca um item que o mesmo pedido desliga
    pub itens: Vec<ItemMinimo>,
    /// Só no Desfazer: um por serviço dos itens (na ordem deles). `None` = não mexer;
    /// `Some(None)` = apagar (o valor não existia); `Some(Some(v))` = gravar `v`
    pub anteriores: Option<Vec<Option<Option<u32>>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoMinimo {
    pub acao: Acao,
    /// Itens cujo `Start` muda; sem repetição, na ordem canônica. Pode ser vazio se houver `juntar`
    pub itens: Vec<ItemMinimo>,
    /// Só no Desfazer: um por serviço dos itens (na ordem deles); `None` = não mexer
    pub anteriores: Option<Vec<Option<Valor>>>,
    pub juntar: Option<Juntar>,
    pub id: String,
}

/// Ordem canônica, sem repetição; lista vazia é aceita aqui (quem chama decide)
fn canonicos_ou_vazio(itens: &[ItemMinimo]) -> Result<Vec<ItemMinimo>, String> {
    let lista: Vec<ItemMinimo> = ItemMinimo::TODOS.into_iter().filter(|i| itens.contains(i)).collect();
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

fn split_valido(v: &Option<u32>) -> bool {
    v.is_none_or(|x| x <= SPLIT_MAXIMO)
}

impl PedidoMinimo {
    pub fn aplicar(itens: &[ItemMinimo], id: &str) -> Result<Self, String> {
        PedidoMinimo::aplicar_juntando(itens, &[], id)
    }

    /// Desliga `itens` e junta os serviços ligados de `juntar` no mesmo `svchost.exe`
    pub fn aplicar_juntando(itens: &[ItemMinimo], juntar: &[ItemMinimo], id: &str) -> Result<Self, String> {
        let juntar = (!juntar.is_empty()).then(|| Juntar { itens: juntar.to_vec(), anteriores: None });
        PedidoMinimo::montar(Acao::Aplicar, itens, None, juntar, id)
    }

    pub fn desfazer(itens: &[ItemMinimo], anteriores: Vec<Option<Valor>>, id: &str) -> Result<Self, String> {
        PedidoMinimo::montar(Acao::Desfazer, itens, Some(anteriores), None, id)
    }

    /// Desfaz o `Start` de `itens` e o `SvcHostSplitDisable` de `juntar` num só UAC
    pub fn desfazer_juntando(itens: &[ItemMinimo], anteriores: Vec<Option<Valor>>, juntar: Option<Juntar>, id: &str) -> Result<Self, String> {
        PedidoMinimo::montar(Acao::Desfazer, itens, Some(anteriores), juntar, id)
    }

    fn montar(acao: Acao, itens: &[ItemMinimo], anteriores: Option<Vec<Option<Valor>>>, juntar: Option<Juntar>, id: &str) -> Result<Self, String> {
        if !id_valido(id) {
            return Err("Identificador de plano inválido.".into());
        }
        let itens = canonicos_ou_vazio(itens)?;
        let juntar = match juntar {
            None => None,
            Some(j) => {
                let lista = canonicos_ou_vazio(&j.itens)?;
                if lista.is_empty() {
                    return Err("Nenhum item a juntar no pedido.".into());
                }
                // Juntar serviço que vai ser desativado não tem efeito. No Desfazer pode haver os dois:
                // o item foi juntado num plano e desligado em outro, e os dois valores voltam
                if acao == Acao::Aplicar && lista.iter().any(|i| itens.contains(i)) {
                    return Err("Um item não pode ser desligado e juntado no mesmo pedido.".into());
                }
                match (acao, &j.anteriores) {
                    (Acao::Aplicar, None) => {}
                    (Acao::Desfazer, Some(v)) if v.len() == total_servicos(&lista) && v.iter().flatten().all(split_valido) => {}
                    (Acao::Desfazer, Some(_)) => return Err("Os valores a juntar não combinam com os itens.".into()),
                    _ => return Err("Pedido incoerente.".into()),
                }
                Some(Juntar { itens: lista, anteriores: j.anteriores })
            }
        };
        if itens.is_empty() && juntar.is_none() {
            return Err("Nenhum item no pedido.".into());
        }
        if let Some(v) = &anteriores {
            if v.len() != total_servicos(&itens) {
                return Err("A quantidade de valores não combina com os itens.".into());
            }
            if !v.iter().flatten().all(valor_valido) {
                return Err("Há um valor anterior fora do esperado; o app não mexe nele.".into());
            }
        }
        if (acao == Acao::Aplicar) == anteriores.is_some() {
            return Err("Pedido incoerente.".into());
        }
        Ok(PedidoMinimo { acao, itens, anteriores, juntar, id: id.to_string() })
    }

    /// `--modo-minimo-elevado <acao> <itens> <valores> <id> [<itens a juntar> <valores a juntar>]`.
    /// `itens` é `-` quando só junta. `valores` é `-` no Aplicar ou uma lista como `3r,-,2d1`
    /// (`-` = não mexer; `2d1` = Start 2 e DelayedAutoStart 1; `r` no fim = o serviço rodava antes). `valores a juntar` é `-` no Aplicar
    /// ou uma lista como `-,sem,0` (`sem` = apagar o valor, que não existia)
    pub fn argumentos(&self) -> Vec<String> {
        let itens = if self.itens.is_empty() { "-".to_string() } else { lista_de_itens(&self.itens) };
        let valores = match &self.anteriores {
            None => "-".to_string(),
            // Desfazer só do juntar: nenhum `Start` a restaurar
            Some(v) if v.is_empty() => "-".to_string(),
            Some(v) => v
                .iter()
                .map(|x| match x {
                    None => "-".to_string(),
                    Some(Valor { start, delayed: None, rodava }) => format!("{start}{}", if *rodava { "r" } else { "" }),
                    Some(Valor { start, delayed: Some(d), rodava }) => format!("{start}d{d}{}", if *rodava { "r" } else { "" }),
                })
                .collect::<Vec<_>>()
                .join(","),
        };
        let mut args = vec![MARCA_ELEVADO.into(), self.acao.texto().into(), itens, valores, self.id.clone()];
        if let Some(j) = &self.juntar {
            let valores = match &j.anteriores {
                None => "-".to_string(),
                Some(v) => v
                    .iter()
                    .map(|x| match x {
                        None => "-".to_string(),
                        Some(None) => "sem".to_string(),
                        Some(Some(n)) => n.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            };
            args.push(lista_de_itens(&j.itens));
            args.push(valores);
        }
        args
    }

    /// Lê e valida os 4 (ou 6) argumentos depois da marca; qualquer coisa fora do formato é recusada
    pub fn de_argumentos(args: &[String]) -> Result<Self, String> {
        let (acao, itens, valores, id, extra) = match args {
            [a, i, v, id] => (a, i, v, id, None),
            [a, i, v, id, ji, jv] => (a, i, v, id, Some((ji, jv))),
            _ => return Err("Quantidade de argumentos inválida.".into()),
        };
        let acao = Acao::de_texto(acao).ok_or("Ação desconhecida.")?;
        let itens = if itens == "-" { vec![] } else { ler_itens(itens)? };
        let juntar = match extra {
            None => None,
            Some((ji, jv)) => {
                let anteriores = match acao {
                    Acao::Aplicar if jv == "-" => None,
                    Acao::Aplicar => return Err("Aplicar não recebe valores.".into()),
                    Acao::Desfazer => Some(jv.split(',').map(ler_split).collect::<Result<Vec<_>, _>>()?),
                };
                Some(Juntar { itens: ler_itens(ji)?, anteriores })
            }
        };
        match acao {
            Acao::Aplicar => {
                if valores != "-" {
                    return Err("Aplicar não recebe valores.".into());
                }
                PedidoMinimo::montar(Acao::Aplicar, &itens, None, juntar, id)
            }
            Acao::Desfazer => {
                // Sem itens de `Start` (só desfaz o juntar), os valores são `-`
                let anteriores = if itens.is_empty() && valores == "-" { vec![] } else { valores.split(',').map(ler_valor).collect::<Result<Vec<_>, _>>()? };
                PedidoMinimo::montar(Acao::Desfazer, &itens, Some(anteriores), juntar, id)
            }
        }
    }
}

fn lista_de_itens(itens: &[ItemMinimo]) -> String {
    itens.iter().map(|i| i.texto()).collect::<Vec<_>>().join(",")
}

fn ler_itens(t: &str) -> Result<Vec<ItemMinimo>, String> {
    t.split(',').map(|x| ItemMinimo::de_texto(x).ok_or_else(|| "Item desconhecido.".to_string())).collect()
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
    let (t, rodava) = t.strip_suffix('r').map_or((t, false), |x| (x, true));
    match t.split_once('d') {
        Some((s, d)) => Ok(Some(Valor { start: numero(s)?, delayed: Some(numero(d)?), rodava })),
        None => Ok(Some(Valor { start: numero(t)?, delayed: None, rodava })),
    }
}

fn ler_split(t: &str) -> Result<Option<Option<u32>>, String> {
    match t {
        "-" => Ok(None),
        "sem" => Ok(Some(None)),
        _ => Ok(Some(Some(numero(t)?))),
    }
}

/// Um serviço a escrever: cada par é (nome do valor, `Some` = grava, `None` = apaga), na ordem
struct Escrita {
    nome: &'static str,
    valores: Vec<(&'static str, Option<u32>)>,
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
    for (valor, v) in &e.valores {
        reg.escrever(&caminho, valor, *v)?;
    }
    Ok(())
}

fn nomes_de(itens: &[ItemMinimo]) -> Vec<&'static str> {
    itens.iter().flat_map(|i| itens::definicao(*i).servicos.iter().copied()).collect()
}

fn escritas_de_start(reg: &dyn RegistroMaquina, pedido: &PedidoMinimo) -> Result<Vec<Escrita>, String> {
    let nomes = nomes_de(&pedido.itens);
    let mut v = vec![];
    match (&pedido.acao, &pedido.anteriores) {
        (Acao::Aplicar, None) => {
            for nome in nomes {
                // Serviço que não existe nesta edição do Windows: não cria a chave
                let Some((start, delayed)) = ler_atual(reg, nome)? else { continue };
                if start > START_MAXIMO || delayed.is_some_and(|d| d > DELAYED_MAXIMO) {
                    return Err(format!("O valor atual de {nome} está fora do esperado; o app não mexe nele."));
                }
                v.push(Escrita { nome, valores: vec![("Start", Some(START_DESATIVADO))] });
            }
        }
        (Acao::Desfazer, Some(anteriores)) if anteriores.len() == nomes.len() && anteriores.iter().flatten().all(valor_valido) => {
            for (nome, a) in nomes.into_iter().zip(anteriores) {
                let Some(a) = a else { continue };
                // Serviço que sumiu do Windows: não há o que restaurar, e os outros seguem
                if ler_atual(reg, nome)?.is_none() {
                    continue;
                }
                v.push(Escrita { nome, valores: vec![("Start", Some(a.start)), ("DelayedAutoStart", a.delayed)] });
            }
        }
        _ => return Err("Pedido incoerente.".into()),
    }
    Ok(v)
}

fn escritas_de_juntar(reg: &dyn RegistroMaquina, acao: Acao, j: &Juntar) -> Result<Vec<Escrita>, String> {
    let nomes = nomes_de(&j.itens);
    let mut v = vec![];
    match (acao, &j.anteriores) {
        (Acao::Aplicar, None) => {
            for nome in nomes {
                // Só o que existe e continua ligado: serviço desativado não roda (RN24d.6)
                let Some((start, _)) = ler_atual(reg, nome)? else { continue };
                let atual = reg.ler(&caminho_servico(nome), SPLIT_NOME)?;
                if start > START_MAXIMO || !split_valido(&atual) {
                    return Err(format!("O valor atual de {nome} está fora do esperado; o app não mexe nele."));
                }
                if start != START_DESATIVADO {
                    v.push(Escrita { nome, valores: vec![(SPLIT_NOME, Some(SPLIT_JUNTAR))] });
                }
            }
        }
        (Acao::Desfazer, Some(anteriores)) if anteriores.len() == nomes.len() && anteriores.iter().flatten().all(split_valido) => {
            for (nome, a) in nomes.into_iter().zip(anteriores) {
                let Some(a) = a else { continue };
                // Serviço que sumiu do Windows: nada a restaurar
                if ler_atual(reg, nome)?.is_none() {
                    continue;
                }
                v.push(Escrita { nome, valores: vec![(SPLIT_NOME, *a)] });
            }
        }
        _ => return Err("Pedido incoerente.".into()),
    }
    Ok(v)
}

/// Executa o pedido no processo elevado. Se uma escrita falhar, devolve os valores que já mexeu
pub fn executar_pedido(reg: &dyn RegistroMaquina, pedido: &PedidoMinimo) -> Result<(), String> {
    let mut escritas = if pedido.itens.is_empty() { vec![] } else { escritas_de_start(reg, pedido)? };
    if let Some(j) = &pedido.juntar {
        escritas.extend(escritas_de_juntar(reg, pedido.acao, j)?);
    }
    // Valor de cada serviço antes de escrever, para devolver se algo falhar no meio
    let mut feitos: Vec<Escrita> = vec![];
    for e in &escritas {
        if ler_atual(reg, e.nome)?.is_none() {
            return Err(format!("O serviço {} não existe mais.", e.nome));
        }
        let caminho = caminho_servico(e.nome);
        let antes = e.valores.iter().map(|(valor, _)| Ok((*valor, reg.ler(&caminho, valor)?))).collect::<Result<Vec<_>, String>>()?;
        let desfazer_este = Escrita { nome: e.nome, valores: antes };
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

/// Executa o pedido e depois cuida dos serviços (D-085): no Aplicar para o que roda, no Desfazer
/// inicia o que rodava antes. Só roda se as escritas deram certo; falha de parada ou de início é
/// ignorada aqui de propósito (o `Start` já gravado fica) e quem relata é a releitura do processo normal
pub fn executar_com_servicos(reg: &dyn RegistroMaquina, sv: &dyn ServicosWindows, pedido: &PedidoMinimo) -> Result<(), String> {
    executar_pedido(reg, pedido)?;
    let nomes = nomes_de(&pedido.itens);
    match (&pedido.acao, &pedido.anteriores) {
        (Acao::Aplicar, _) => {
            for nome in nomes {
                if matches!(ler_atual(reg, nome), Ok(Some((START_DESATIVADO, _)))) {
                    let _ = parar_se_rodando(sv, nome);
                }
            }
        }
        (Acao::Desfazer, Some(anteriores)) => {
            for (nome, a) in nomes.into_iter().zip(anteriores) {
                let Some(a) = a.filter(|a| a.rodava) else { continue };
                // Só inicia se o `Start` foi mesmo restaurado
                if matches!(ler_atual(reg, nome), Ok(Some((atual, _))) if atual == a.start) {
                    let _ = iniciar_se_parado(sv, nome);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Chamado no começo de `run()`: se o programa foi aberto como processo elevado do Modo mínimo,
/// executa o pedido e devolve o código de saída (0 = escreveu, 1 = falhou, 2 = pedido inválido)
pub fn tratar_se_elevado(args: &[String], reg: &dyn RegistroMaquina, sv: &dyn ServicosWindows) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(MARCA_ELEVADO) {
        return None;
    }
    let pedido = match PedidoMinimo::de_argumentos(&args[2..]) {
        Ok(p) => p,
        Err(_) => return Some(2),
    };
    Some(if executar_com_servicos(reg, sv, &pedido).is_ok() { 0 } else { 1 })
}

/// Lê o código de saída do script de `montar_script_com_codigo` (10 + o código do processo
/// elevado). Dá à tela o motivo da falha; quem decide se deu certo continua sendo a releitura
pub fn interpretar_codigo(codigo: Option<i32>) -> ResultadoElevacao {
    match codigo {
        Some(223) => ResultadoElevacao::Negado,
        Some(10) => ResultadoElevacao::Executado { erro: None },
        Some(11) => ResultadoElevacao::Executado { erro: Some("O processo com administrador não conseguiu gravar no registro (código 1)".into()) },
        Some(12) => ResultadoElevacao::Executado { erro: Some("O processo com administrador recusou o pedido por estar fora do formato (código 2)".into()) },
        Some(c) => ResultadoElevacao::NaoIniciou(format!("O PowerShell terminou com o código {c}.")),
        None => ResultadoElevacao::NaoIniciou("O PowerShell foi encerrado antes de terminar.".into()),
    }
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
    use crate::otimizacoes::modo_minimo::servicos::teste::ServicosFalsos;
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
        pub servicos: Arc<ServicosFalsos>,
        pub comportamento: Mutex<Comportamento>,
        pub pedidos: Mutex<Vec<PedidoMinimo>>,
    }

    impl ElevadorFalso {
        pub fn novo(reg: Arc<RegistroFalso>, servicos: Arc<ServicosFalsos>, c: Comportamento) -> Self {
            ElevadorFalso { reg, servicos, comportamento: Mutex::new(c), pedidos: Mutex::new(vec![]) }
        }
    }

    impl ElevadorMinimo for ElevadorFalso {
        fn executar(&self, pedido: &PedidoMinimo) -> ResultadoElevacao {
            self.pedidos.lock().unwrap().push(pedido.clone());
            match *self.comportamento.lock().unwrap() {
                Comportamento::Aprovado => {
                    // Passa pela linha de comando de verdade: o que o processo elevado receberia
                    let recebido = PedidoMinimo::de_argumentos(&pedido.argumentos()[1..]).unwrap();
                    ResultadoElevacao::Executado { erro: executar_com_servicos(&*self.reg, &*self.servicos, &recebido).err() }
                }
                Comportamento::Negado => ResultadoElevacao::Negado,
                Comportamento::FalhaAoEscrever => {
                    *self.reg.falhar_escrita.lock().unwrap() = true;
                    let r = executar_com_servicos(&*self.reg, &*self.servicos, pedido);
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
    use crate::otimizacoes::avancado::elevacao::{argumento_seguro, montar_script_com_codigo, montar_script_de};
    use crate::otimizacoes::avancado::itens::teste::RegistroFalso;
    use crate::otimizacoes::modo_minimo::servicos::EstadoServico;
    use crate::otimizacoes::modo_minimo::servicos::teste::ServicosFalsos;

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

    fn split(reg: &RegistroFalso, nome: &str) -> Option<u32> {
        reg.valor(&caminho_servico(nome), SPLIT_NOME)
    }

    #[test]
    fn linha_de_comando_ida_e_volta() {
        let a = PedidoMinimo::aplicar(&[ItemMinimo::DiagTrack, ItemMinimo::Fax], ID).unwrap();
        // Ordem canônica, não a que veio
        assert_eq!(a.argumentos(), vec!["--modo-minimo-elevado", "aplicar", "fax,diag_track", "-", ID]);
        assert_eq!(PedidoMinimo::de_argumentos(&a.argumentos()[1..]).unwrap(), a);
        let d = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::Xbox],
            vec![Some(Valor { start: 2, delayed: Some(1), rodava: false }), None, Some(Valor { start: 3, delayed: None, rodava: false }), None, None],
            ID,
        )
        .unwrap();
        assert_eq!(d.argumentos()[3], "2d1,-,3,-,-");
        assert_eq!(PedidoMinimo::de_argumentos(&d.argumentos()[1..]).unwrap(), d);
    }

    #[test]
    fn linha_de_comando_com_juntar_ida_e_volta() {
        let a = PedidoMinimo::aplicar_juntando(&[ItemMinimo::Fax], &[ItemMinimo::Bluetooth, ItemMinimo::Impressao], ID).unwrap();
        assert_eq!(a.argumentos(), vec!["--modo-minimo-elevado", "aplicar", "fax", "-", ID, "impressao,bluetooth", "-"]);
        assert_eq!(PedidoMinimo::de_argumentos(&a.argumentos()[1..]).unwrap(), a);
        // Só juntar, sem desligar nada
        let so = PedidoMinimo::aplicar_juntando(&[], &[ItemMinimo::Impressao], ID).unwrap();
        assert_eq!(so.argumentos()[2], "-");
        assert_eq!(PedidoMinimo::de_argumentos(&so.argumentos()[1..]).unwrap(), so);
        let j = Juntar { itens: vec![ItemMinimo::Impressao], anteriores: Some(vec![Some(None), Some(Some(0))]) };
        let d = PedidoMinimo::desfazer_juntando(&[], vec![], Some(j), ID).unwrap();
        assert_eq!(&d.argumentos()[2..], &["-", "-", ID, "impressao", "sem,0"]);
        assert_eq!(PedidoMinimo::de_argumentos(&d.argumentos()[1..]).unwrap(), d);
        // Todos os argumentos passam pelo filtro de caracteres do PowerShell
        for p in [a, so, d] {
            assert!(montar_script_com_codigo(MARCA_ELEVADO, "C:\\app.exe", &p.argumentos(), argumento_seguro).is_ok());
        }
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
            // Só "-" sem juntar: nada a fazer
            texto(&["aplicar", "-", "-", ID]),
            texto(&["desfazer", "-", "-", ID]),
        ] {
            assert!(PedidoMinimo::de_argumentos(&ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn linha_de_comando_do_juntar_recusa_o_que_nao_e_da_lista() {
        assert!(PedidoMinimo::de_argumentos(&texto(&["aplicar", "-", "-", ID, "impressao", "-"])).is_ok());
        for ruim in [
            texto(&["aplicar", "-", "-", ID, "windefend", "-"]),
            texto(&["aplicar", "-", "-", ID, "Spooler", "-"]),
            texto(&["aplicar", "-", "-", ID, "-", "-"]),
            texto(&["aplicar", "-", "-", ID, "", "-"]),
            texto(&["aplicar", "-", "-", ID, "impressao,impressao", "-"]),
            texto(&["aplicar", "-", "-", ID, "impressao", "1"]),
            texto(&["aplicar", "-", "-", ID, "impressao"]),
            // O mesmo item desligado e juntado
            texto(&["aplicar", "impressao", "-", ID, "impressao", "-"]),
            texto(&["desfazer", "-", "-", ID, "impressao", "2,-"]),
            texto(&["desfazer", "-", "-", ID, "impressao", "-"]),
            texto(&["desfazer", "-", "-", ID, "impressao", "sem,-,-"]),
            texto(&["desfazer", "-", "-", ID, "impressao", "nada,-"]),
            texto(&["desfazer", "-", "-", ID, "impressao", "-1,-"]),
        ] {
            assert!(PedidoMinimo::de_argumentos(&ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn script_do_powershell_aceita_a_linha_de_comando_do_pedido() {
        let d = PedidoMinimo::desfazer(&[ItemMinimo::Xbox], vec![Some(Valor { start: 2, delayed: Some(1), rodava: false }), None, None, None], ID).unwrap();
        for p in [PedidoMinimo::aplicar(&ItemMinimo::TODOS, ID).unwrap(), d] {
            let s = montar_script_de(MARCA_ELEVADO, "C:\\app.exe", &p.argumentos(), argumento_seguro).unwrap();
            assert!(s.contains("--modo-minimo-elevado"));
        }
    }

    #[test]
    fn script_com_codigo_repassa_a_saida_do_processo_elevado() {
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax], ID).unwrap();
        let s = montar_script_com_codigo(MARCA_ELEVADO, "C:\\app.exe", &p.argumentos(), argumento_seguro).unwrap();
        assert!(s.contains("-PassThru") && s.contains("exit (10 + $p.ExitCode)") && s.contains("exit 223"), "{s}");
        // O script dos outros fluxos não muda
        let antigo = montar_script_de(MARCA_ELEVADO, "C:\\app.exe", &p.argumentos(), argumento_seguro).unwrap();
        assert!(!antigo.contains("PassThru"));
    }

    #[test]
    fn codigo_de_saida_vira_motivo_legivel() {
        assert_eq!(interpretar_codigo(Some(223)), ResultadoElevacao::Negado);
        assert_eq!(interpretar_codigo(Some(10)), ResultadoElevacao::Executado { erro: None });
        let ResultadoElevacao::Executado { erro: Some(e) } = interpretar_codigo(Some(11)) else { panic!("11") };
        assert!(e.contains("não conseguiu gravar") && e.contains("código 1"), "{e}");
        let ResultadoElevacao::Executado { erro: Some(e) } = interpretar_codigo(Some(12)) else { panic!("12") };
        assert!(e.contains("código 2"), "{e}");
        assert!(matches!(interpretar_codigo(Some(1)), ResultadoElevacao::NaoIniciou(_)));
        assert!(matches!(interpretar_codigo(None), ResultadoElevacao::NaoIniciou(_)));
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
    fn juntar_grava_so_nos_servicos_ligados_dos_itens_e_nada_mais() {
        let reg = RegistroFalso::default();
        def_start(&reg, "Spooler", 2, None);
        def_start(&reg, "PrintWorkFlowUserSvc", 4, None);
        def_start(&reg, "bthserv", 3, None);
        def_start(&reg, "Fax", 3, None);
        let p = PedidoMinimo::aplicar_juntando(&[ItemMinimo::Fax], &[ItemMinimo::Impressao, ItemMinimo::Bluetooth], ID).unwrap();
        executar_pedido(&reg, &p).unwrap();
        assert_eq!((split(&reg, "Spooler"), split(&reg, "bthserv")), (Some(1), Some(1)));
        assert_eq!(split(&reg, "PrintWorkFlowUserSvc"), None, "desativado não roda: não junta");
        assert_eq!(split(&reg, "BTAGService"), None, "não cria a chave de serviço que não existe");
        assert_eq!((start(&reg, "Fax"), split(&reg, "Fax")), (Some(4), None), "o item desligado não é juntado");
        assert_eq!(start(&reg, "Spooler"), Some(2), "juntar não mexe no Start");
        assert_eq!(*reg.escritas.lock().unwrap(), 3);
    }

    #[test]
    fn desfazer_do_juntar_restaura_ou_apaga() {
        let reg = RegistroFalso::default();
        def_start(&reg, "Spooler", 2, None);
        def_start(&reg, "PrintWorkFlowUserSvc", 3, None);
        reg.definir(&caminho_servico("Spooler"), SPLIT_NOME, 1);
        reg.definir(&caminho_servico("PrintWorkFlowUserSvc"), SPLIT_NOME, 1);
        let j = Juntar { itens: vec![ItemMinimo::Impressao], anteriores: Some(vec![Some(None), Some(Some(0))]) };
        executar_pedido(&reg, &PedidoMinimo::desfazer_juntando(&[], vec![], Some(j), ID).unwrap()).unwrap();
        assert_eq!(split(&reg, "Spooler"), None, "não existia: foi apagado");
        assert_eq!(split(&reg, "PrintWorkFlowUserSvc"), Some(0));
    }

    #[test]
    fn desfazer_pula_servico_que_nao_existe_mais_e_restaura_os_outros() {
        let reg = RegistroFalso::default();
        def_start(&reg, "Fax", 4, None);
        // DiagTrack sumiu do Windows
        let p = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::DiagTrack],
            vec![Some(Valor { start: 3, delayed: None, rodava: false }), Some(Valor { start: 2, delayed: None, rodava: false })],
            ID,
        )
        .unwrap();
        executar_pedido(&reg, &p).unwrap();
        assert_eq!((start(&reg, "Fax"), start(&reg, "DiagTrack")), (Some(3), None), "não recria a chave");
    }

    #[test]
    fn desfazer_do_juntar_pula_servico_que_nao_existe_mais() {
        let reg = RegistroFalso::default();
        def_start(&reg, "PrintWorkFlowUserSvc", 3, None);
        reg.definir(&caminho_servico("PrintWorkFlowUserSvc"), SPLIT_NOME, 1);
        // Spooler sumiu
        let j = Juntar { itens: vec![ItemMinimo::Impressao], anteriores: Some(vec![Some(None), Some(Some(0))]) };
        executar_pedido(&reg, &PedidoMinimo::desfazer_juntando(&[], vec![], Some(j), ID).unwrap()).unwrap();
        assert_eq!((split(&reg, "Spooler"), split(&reg, "PrintWorkFlowUserSvc")), (None, Some(0)));
    }

    #[test]
    fn juntar_recusa_valor_atual_fora_do_esperado() {
        let reg = RegistroFalso::default();
        def_start(&reg, "Spooler", 2, None);
        reg.definir(&caminho_servico("Spooler"), SPLIT_NOME, 7);
        let p = PedidoMinimo::aplicar_juntando(&[], &[ItemMinimo::Impressao], ID).unwrap();
        assert!(executar_pedido(&reg, &p).is_err());
        assert_eq!(split(&reg, "Spooler"), Some(7));
    }

    #[test]
    fn desfazer_restaura_start_e_delayed_inclusive_apagando_o_que_nao_existia() {
        let reg = RegistroFalso::default();
        def_start(&reg, "DiagTrack", 4, Some(1));
        def_start(&reg, "Fax", 4, None);
        let p = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::DiagTrack],
            vec![Some(Valor { start: 3, delayed: None, rodava: false }), Some(Valor { start: 2, delayed: Some(0), rodava: false })],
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
    fn falha_no_juntar_devolve_tambem_o_start_ja_desligado() {
        let reg = NegaServico { dentro: RegistroFalso::default(), nega: "bthserv" };
        def_start(&reg.dentro, "Fax", 3, None);
        def_start(&reg.dentro, "Spooler", 2, None);
        def_start(&reg.dentro, "bthserv", 3, None);
        let p = PedidoMinimo::aplicar_juntando(&[ItemMinimo::Fax], &[ItemMinimo::Impressao, ItemMinimo::Bluetooth], ID).unwrap();
        assert!(executar_pedido(&reg, &p).unwrap_err().contains("bthserv"));
        assert_eq!(start(&reg.dentro, "Fax"), Some(3));
        assert_eq!((split(&reg.dentro, "Spooler"), split(&reg.dentro, "bthserv")), (None, None));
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
    fn linha_de_comando_leva_o_rodava_e_recusa_r_solto() {
        let d = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::Xbox],
            vec![Some(Valor { start: 2, delayed: Some(1), rodava: true }), None, Some(Valor { start: 3, delayed: None, rodava: true }), None, None],
            ID,
        )
        .unwrap();
        assert_eq!(d.argumentos()[3], "2d1r,-,3r,-,-");
        assert_eq!(PedidoMinimo::de_argumentos(&d.argumentos()[1..]).unwrap(), d);
        assert!(montar_script_com_codigo(MARCA_ELEVADO, "C:\\app.exe", &d.argumentos(), argumento_seguro).is_ok());
        for ruim in ["r,-,-,-,-", "3rr,-,-,-,-", "3dr,-,-,-,-", "3R,-,-,-,-"] {
            assert!(PedidoMinimo::de_argumentos(&texto(&["desfazer", "fax,xbox", ruim, ID])).is_err(), "{ruim}");
        }
        // Registro antigo (sem `r`) segue valendo: nada roda de volta
        let antigo = PedidoMinimo::de_argumentos(&texto(&["desfazer", "fax", "3", ID])).unwrap();
        assert_eq!(antigo.anteriores, Some(vec![Some(Valor { start: 3, delayed: None, rodava: false })]));
    }

    #[test]
    fn aplicar_grava_o_start_e_para_so_o_que_roda() {
        let reg = RegistroFalso::default();
        let sv = ServicosFalsos::default();
        def_start(&reg, "Fax", 3, None);
        def_start(&reg, "DiagTrack", 2, None);
        sv.definir("Fax", EstadoServico::Parado);
        sv.definir("DiagTrack", EstadoServico::Rodando);
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax, ItemMinimo::DiagTrack], ID).unwrap();
        executar_com_servicos(&reg, &sv, &p).unwrap();
        assert_eq!((start(&reg, "Fax"), start(&reg, "DiagTrack")), (Some(4), Some(4)));
        assert_eq!(sv.chamadas(), vec!["parar DiagTrack"], "o já parado não recebe sc stop");
        assert_eq!(sv.estado_de("DiagTrack"), Some(EstadoServico::Parado));
    }

    #[test]
    fn falha_de_parada_mantem_o_start_e_nao_muda_o_codigo_de_saida() {
        let reg = RegistroFalso::default();
        let sv = ServicosFalsos::default();
        def_start(&reg, "Fax", 3, None);
        def_start(&reg, "DiagTrack", 2, None);
        sv.definir("Fax", EstadoServico::Rodando);
        sv.definir("DiagTrack", EstadoServico::Rodando);
        sv.nao_para.lock().unwrap().insert("Fax".into());
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax, ItemMinimo::DiagTrack], ID).unwrap();
        assert!(executar_com_servicos(&reg, &sv, &p).is_ok());
        assert_eq!(start(&reg, "Fax"), Some(4), "o Start não é desfeito");
        assert_eq!(sv.estado_de("Fax"), Some(EstadoServico::Rodando));
        assert_eq!(sv.estado_de("DiagTrack"), Some(EstadoServico::Parado), "a falha de um não impede o próximo");
        // Pelo ponto de entrada do processo elevado: ainda sai com 0
        def_start(&reg, "Fax", 3, None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", MARCA_ELEVADO, "aplicar", "fax", "-", ID]), &reg, &sv), Some(0));
    }

    #[test]
    fn escrita_que_falha_nao_para_servico_nenhum() {
        let reg = NegaServico { dentro: RegistroFalso::default(), nega: "DiagTrack" };
        let sv = ServicosFalsos::default();
        def_start(&reg.dentro, "Fax", 3, None);
        def_start(&reg.dentro, "DiagTrack", 2, None);
        sv.definir("Fax", EstadoServico::Rodando);
        sv.definir("DiagTrack", EstadoServico::Rodando);
        let p = PedidoMinimo::aplicar(&[ItemMinimo::Fax, ItemMinimo::DiagTrack], ID).unwrap();
        assert!(executar_com_servicos(&reg, &sv, &p).is_err());
        assert!(sv.chamadas().is_empty());
    }

    #[test]
    fn desfazer_restaura_o_start_e_inicia_so_quem_rodava() {
        let reg = RegistroFalso::default();
        let sv = ServicosFalsos::default();
        def_start(&reg, "Fax", 4, None);
        def_start(&reg, "DiagTrack", 4, None);
        sv.definir("Fax", EstadoServico::Parado);
        sv.definir("DiagTrack", EstadoServico::Parado);
        let p = PedidoMinimo::desfazer(
            &[ItemMinimo::Fax, ItemMinimo::DiagTrack],
            vec![Some(Valor { start: 3, delayed: None, rodava: false }), Some(Valor { start: 2, delayed: None, rodava: true })],
            ID,
        )
        .unwrap();
        executar_com_servicos(&reg, &sv, &p).unwrap();
        assert_eq!((start(&reg, "Fax"), start(&reg, "DiagTrack")), (Some(3), Some(2)));
        assert_eq!(sv.chamadas(), vec!["iniciar DiagTrack"]);
    }

    #[test]
    fn falha_ao_iniciar_mantem_o_start_restaurado() {
        let reg = RegistroFalso::default();
        let sv = ServicosFalsos::default();
        def_start(&reg, "DiagTrack", 4, None);
        sv.definir("DiagTrack", EstadoServico::Parado);
        sv.nao_inicia.lock().unwrap().insert("DiagTrack".into());
        let p = PedidoMinimo::desfazer(&[ItemMinimo::DiagTrack], vec![Some(Valor { start: 2, delayed: None, rodava: true })], ID).unwrap();
        assert!(executar_com_servicos(&reg, &sv, &p).is_ok());
        assert_eq!(start(&reg, "DiagTrack"), Some(2));
        assert_eq!(sv.estado_de("DiagTrack"), Some(EstadoServico::Parado));
    }

    #[test]
    fn marca_so_ativa_com_a_marca_exata_e_pedido_ruim_sai_com_2() {
        let reg = RegistroFalso::default();
        let sv = ServicosFalsos::default();
        assert_eq!(tratar_se_elevado(&texto(&["app.exe"]), &reg, &sv), None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", "--avancado-elevado"]), &reg, &sv), None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", MARCA_ELEVADO, "aplicar", "fax"]), &reg, &sv), Some(2));
        def_start(&reg, "Fax", 3, None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", MARCA_ELEVADO, "aplicar", "fax", "-", ID]), &reg, &sv), Some(0));
        assert_eq!(start(&reg, "Fax"), Some(4));
    }
}
