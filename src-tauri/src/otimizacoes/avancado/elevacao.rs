//! Elevação (RN24b.3, D-035, D-046). O programa se reabre pelo PowerShell com `-Verb RunAs` e uma
//! linha de comando de 4 argumentos, todos de lista fechada ou validados: ação, item, valores
//! anteriores (só no Desfazer) e id do plano. Nenhum caminho, chave ou valor livre atravessa a
//! linha de comando: no Aplicar, o valor vem da definição; no Desfazer, cada valor é conferido
//! contra o máximo do item. O processo elevado executa SÓ esse pedido e devolve o resultado num
//! arquivo; quem decide se deu certo é o processo normal, relendo o registro.

// O pedido por PowerShell só é montado no Windows; nos outros sistemas as peças ficam só nos testes
#![cfg_attr(not(windows), allow(dead_code))]

use super::itens::{self, Acao, ItemAvancado, RegistroMaquina};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Primeiro argumento que faz o programa se comportar como processo elevado, sem abrir janela
pub const MARCA_ELEVADO: &str = "--avancado-elevado";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoElevado {
    pub acao: Acao,
    pub item: ItemAvancado,
    /// Só no Desfazer: o valor anterior de cada entrada (`None` = a chave não existia)
    pub anteriores: Option<Vec<Option<u32>>>,
    /// Id do plano (32 hexadecimais); dá o nome do arquivo de resposta
    pub id: String,
}

pub(crate) fn id_valido(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl PedidoElevado {
    pub fn aplicar(item: ItemAvancado, id: &str) -> Result<Self, String> {
        if !id_valido(id) {
            return Err("Identificador de plano inválido.".into());
        }
        Ok(PedidoElevado { acao: Acao::Aplicar, item, anteriores: None, id: id.to_string() })
    }

    pub fn desfazer(item: ItemAvancado, anteriores: Vec<Option<u32>>, id: &str) -> Result<Self, String> {
        if !id_valido(id) {
            return Err("Identificador de plano inválido.".into());
        }
        itens::validar_valores(itens::definicao(item), &anteriores)?;
        Ok(PedidoElevado { acao: Acao::Desfazer, item, anteriores: Some(anteriores), id: id.to_string() })
    }

    /// Argumentos depois do executável: `--avancado-elevado <acao> <item> <valores> <id>`.
    /// `valores` é `-` no Aplicar ou uma lista como `n,2` (`n` = a chave não existia)
    pub fn argumentos(&self) -> Vec<String> {
        let valores = match &self.anteriores {
            None => "-".to_string(),
            Some(v) => v.iter().map(|x| x.map_or("n".to_string(), |n| n.to_string())).collect::<Vec<_>>().join(","),
        };
        vec![MARCA_ELEVADO.into(), self.acao.texto().into(), self.item.texto().into(), valores, self.id.clone()]
    }

    /// Lê e valida os 4 argumentos depois da marca; qualquer coisa fora do formato é recusada
    pub fn de_argumentos(args: &[String]) -> Result<Self, String> {
        let [acao, item, valores, id] = args else { return Err("Quantidade de argumentos inválida.".into()) };
        let acao = Acao::de_texto(acao).ok_or("Ação desconhecida.")?;
        let item = ItemAvancado::de_texto(item).ok_or("Item desconhecido.")?;
        match acao {
            Acao::Aplicar => {
                if valores != "-" {
                    return Err("Aplicar não recebe valores.".into());
                }
                PedidoElevado::aplicar(item, id)
            }
            Acao::Desfazer => {
                let anteriores = valores
                    .split(',')
                    .map(|t| match t {
                        "n" => Ok(None),
                        // Só dígitos: sem sinal, espaço ou prefixo
                        t if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => {
                            t.parse::<u32>().map(Some).map_err(|_| "Valor fora do intervalo.".to_string())
                        }
                        _ => Err("Valor inválido.".to_string()),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                PedidoElevado::desfazer(item, anteriores, id)
            }
        }
    }
}

/// Executa o pedido no processo elevado. Confere de novo a indisponibilidade e devolve o que já
/// escreveu se uma escrita falhar no meio
pub fn executar_pedido(reg: &dyn RegistroMaquina, pedido: &PedidoElevado) -> Result<(), String> {
    let def = itens::definicao(pedido.item);
    if let Some(motivo) = itens::indisponivel(reg, def)? {
        return Err(format!("Indisponível: {motivo}"));
    }
    let alvo: Vec<Option<u32>> = match (&pedido.acao, &pedido.anteriores) {
        (Acao::Aplicar, None) => def.entradas.iter().map(|e| Some(e.aplicado)).collect(),
        (Acao::Desfazer, Some(v)) => {
            itens::validar_valores(def, v)?;
            v.clone()
        }
        _ => return Err("Pedido incoerente.".into()),
    };
    let antes = itens::ler_item(reg, def)?;
    for (i, (e, v)) in def.entradas.iter().zip(&alvo).enumerate() {
        if let Err(erro) = reg.escrever(e.caminho, e.nome, *v) {
            for (j, a) in antes.iter().enumerate().take(i) {
                let _ = reg.escrever(def.entradas[j].caminho, def.entradas[j].nome, *a);
            }
            return Err(format!("Não foi possível escrever {}: {erro}", e.nome));
        }
    }
    Ok(())
}

// ---- Resposta do processo elevado ----

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Resposta {
    ok: bool,
    erro: Option<String>,
}

pub fn caminho_resposta(id: &str) -> Option<PathBuf> {
    id_valido(id).then(|| std::env::temp_dir().join(format!("otimizaai-avancado-{id}.json")))
}

fn gravar_resposta(id: &str, r: &Result<(), String>) {
    let Some(caminho) = caminho_resposta(id) else { return };
    let resposta = Resposta { ok: r.is_ok(), erro: r.as_ref().err().cloned() };
    if let Ok(json) = serde_json::to_string(&resposta) {
        let _ = std::fs::write(caminho, json);
    }
}

/// Lê e apaga o arquivo. `None` = não há resposta legível (só informativa: a verdade é o registro)
pub fn ler_resposta(id: &str) -> Option<Result<(), String>> {
    let caminho = caminho_resposta(id)?;
    let texto = std::fs::read_to_string(&caminho).ok()?;
    let _ = std::fs::remove_file(&caminho);
    let r: Resposta = serde_json::from_str(&texto).ok()?;
    Some(if r.ok { Ok(()) } else { Err(r.erro.unwrap_or_else(|| "Falha sem detalhe.".into())) })
}

pub fn apagar_resposta(id: &str) {
    if let Some(c) = caminho_resposta(id) {
        let _ = std::fs::remove_file(c);
    }
}

/// Chamado no começo de `run()`: se o programa foi aberto como processo elevado, executa o pedido
/// e devolve o código de saída (o programa então sai sem abrir janela). Senão, `None`
pub fn tratar_se_elevado(args: &[String], reg: &dyn RegistroMaquina) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(MARCA_ELEVADO) {
        return None;
    }
    let pedido = match PedidoElevado::de_argumentos(&args[2..]) {
        Ok(p) => p,
        Err(_) => return Some(2),
    };
    let r = executar_pedido(reg, &pedido);
    gravar_resposta(&pedido.id, &r);
    Some(if r.is_ok() { 0 } else { 1 })
}

// ---- Quem pede a elevação ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoElevacao {
    /// O processo elevado rodou e terminou; `erro` é o que ele disse (se disse). Não prova nada:
    /// o chamador relê o registro
    Executado { erro: Option<String> },
    /// O usuário recusou o UAC
    Negado,
    /// Não deu para abrir o processo elevado
    NaoIniciou(String),
}

/// Interface da elevação: no Windows é o PowerShell; nos testes, uma versão falsa
pub trait Elevador: Send + Sync {
    fn executar(&self, pedido: &PedidoElevado) -> ResultadoElevacao;
}

/// Só estes caracteres atravessam para o PowerShell: os argumentos da lista fechada já os respeitam
pub(crate) fn argumento_seguro(a: &str) -> bool {
    !a.is_empty() && a.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b','))
}

/// Dentro de aspas simples do PowerShell, só a própria aspa precisa de escape (dobrada), e ele
/// trata também as aspas tipográficas como aspas simples
fn escapar_aspas_simples(texto: &str) -> String {
    texto.chars().flat_map(|c| if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') { vec![c, c] } else { vec![c] }).collect()
}

/// Texto do `-Command`. Sai com 223 se o usuário cancelou o UAC (erro 1223 do Windows), com 1 em
/// outra falha ao iniciar e com 0 quando o processo elevado rodou até o fim
// PREMISSA: Start-Process -Verb RunAs cancelado lança exceção com NativeErrorCode 1223 (conferir na VM)
pub fn montar_script(exe: &str, argumentos: &[String]) -> Result<String, String> {
    montar_script_de(MARCA_ELEVADO, exe, argumentos, argumento_seguro)
}

/// Igual, para qualquer marca de processo elevado (o DNS tem a sua) e a sua lista de caracteres seguros
pub fn montar_script_de(marca: &str, exe: &str, argumentos: &[String], seguro: fn(&str) -> bool) -> Result<String, String> {
    montar(marca, exe, argumentos, seguro, false)
}

/// Igual, mas sai com 10 + o código de saída do processo elevado (10 = rodou bem), para o chamador
/// dizer o motivo da falha. 223 e 1 continuam sendo UAC cancelado e falha ao iniciar
// PREMISSA: com -PassThru -Wait, `$p.ExitCode` traz o código do processo elevado (conferir na VM).
// Se vier vazio, sai 10: a releitura do registro continua decidindo se deu certo
pub fn montar_script_com_codigo(marca: &str, exe: &str, argumentos: &[String], seguro: fn(&str) -> bool) -> Result<String, String> {
    montar(marca, exe, argumentos, seguro, true)
}

fn montar(marca: &str, exe: &str, argumentos: &[String], seguro: fn(&str) -> bool, repassar_codigo: bool) -> Result<String, String> {
    if exe.is_empty() || exe.contains('\0') || exe.contains('\n') || exe.contains('\r') {
        return Err("Caminho do programa inválido.".into());
    }
    if argumentos.first().map(String::as_str) != Some(marca) {
        return Err("Argumentos fora do formato.".into());
    }
    // A marca começa com "--"; o resto precisa ser da lista de caracteres seguros
    if !argumentos[1..].iter().all(|a| seguro(a) || id_valido(a)) {
        return Err("Argumento com caracteres não permitidos.".into());
    }
    let lista = argumentos.join(" ");
    let (antes, depois) = if repassar_codigo { ("$p = ", " -PassThru -ErrorAction Stop; exit (10 + $p.ExitCode)") } else { ("", " -ErrorAction Stop") };
    Ok(format!(
        "try {{ {antes}Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -Wait{depois} }} catch {{ $e = $_.Exception; while ($e.InnerException) {{ $e = $e.InnerException }}; if ($e.NativeErrorCode -eq 1223) {{ exit 223 }} else {{ exit 1 }} }}",
        escapar_aspas_simples(exe),
        lista
    ))
}

/// Interpreta o que o PowerShell devolveu (código de saída) sem tocar no sistema
pub fn interpretar_saida(codigo: Option<i32>, id: &str) -> ResultadoElevacao {
    match codigo {
        Some(223) => ResultadoElevacao::Negado,
        Some(0) => ResultadoElevacao::Executado { erro: ler_resposta(id).and_then(|r| r.err()) },
        Some(c) => ResultadoElevacao::NaoIniciou(format!("O PowerShell terminou com o código {c}.")),
        None => ResultadoElevacao::NaoIniciou("O PowerShell foi encerrado antes de terminar.".into()),
    }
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
        /// UAC aprovado, mas a escrita falha (acesso negado no registro)
        FalhaAoAplicar,
        /// O processo diz que deu certo, mas nada muda no registro
        NaoConfirma,
        /// Escreve só a primeira entrada e depois falha, sem devolver
        Parcial,
        NaoAbre,
    }

    pub struct ElevadorFalso {
        pub reg: Arc<RegistroFalso>,
        pub comportamento: Mutex<Comportamento>,
        pub pedidos: Mutex<Vec<PedidoElevado>>,
        /// Chamado durante a espera do UAC (para observar a fase e tentar repetir a ação)
        pub durante: Mutex<Option<Box<dyn Fn() + Send>>>,
    }

    impl ElevadorFalso {
        pub fn novo(reg: Arc<RegistroFalso>, c: Comportamento) -> Self {
            ElevadorFalso { reg, comportamento: Mutex::new(c), pedidos: Mutex::new(vec![]), durante: Mutex::new(None) }
        }
    }

    impl Elevador for ElevadorFalso {
        fn executar(&self, pedido: &PedidoElevado) -> ResultadoElevacao {
            self.pedidos.lock().unwrap().push(pedido.clone());
            if let Some(f) = self.durante.lock().unwrap().as_ref() {
                f();
            }
            match *self.comportamento.lock().unwrap() {
                Comportamento::Aprovado => {
                    // Passa pela linha de comando de verdade: o que o processo elevado receberia
                    let args = pedido.argumentos();
                    let recebido = PedidoElevado::de_argumentos(&args[1..]).unwrap();
                    ResultadoElevacao::Executado { erro: executar_pedido(&*self.reg, &recebido).err() }
                }
                Comportamento::Negado => ResultadoElevacao::Negado,
                Comportamento::FalhaAoAplicar => {
                    *self.reg.falhar_escrita.lock().unwrap() = true;
                    let r = executar_pedido(&*self.reg, pedido);
                    *self.reg.falhar_escrita.lock().unwrap() = false;
                    ResultadoElevacao::Executado { erro: r.err() }
                }
                Comportamento::NaoConfirma => ResultadoElevacao::Executado { erro: None },
                Comportamento::Parcial => {
                    let def = itens::definicao(pedido.item);
                    let e = def.entradas[0];
                    let v = pedido.anteriores.as_ref().map_or(Some(e.aplicado), |a| a[0]);
                    let _ = self.reg.escrever(e.caminho, e.nome, v);
                    ResultadoElevacao::Executado { erro: Some("falhou no meio".into()) }
                }
                Comportamento::NaoAbre => ResultadoElevacao::NaoIniciou("PowerShell ausente".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::teste::*;
    use super::*;
    use crate::otimizacoes::avancado::itens::teste::RegistroFalso;
    use std::sync::Arc;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn args(p: &PedidoElevado) -> Vec<String> {
        p.argumentos()[1..].to_vec()
    }

    #[test]
    fn linha_de_comando_ida_e_volta_para_todo_item_e_acao() {
        for item in ItemAvancado::TODOS {
            let a = PedidoElevado::aplicar(item, ID).unwrap();
            assert_eq!(PedidoElevado::de_argumentos(&args(&a)).unwrap(), a);
            let n = itens::definicao(item).entradas.len();
            let d = PedidoElevado::desfazer(item, vec![None; n], ID).unwrap();
            assert_eq!(PedidoElevado::de_argumentos(&args(&d)).unwrap(), d);
            let d = PedidoElevado::desfazer(item, vec![Some(1); n], ID).unwrap();
            assert_eq!(PedidoElevado::de_argumentos(&args(&d)).unwrap(), d);
        }
        let p = PedidoElevado::aplicar(ItemAvancado::Hags, ID).unwrap();
        assert_eq!(p.argumentos(), vec!["--avancado-elevado", "aplicar", "hags", "-", ID]);
        let d = PedidoElevado::desfazer(ItemAvancado::VbsHvci, vec![None, Some(1)], ID).unwrap();
        assert_eq!(d.argumentos()[3], "n,1");
    }

    fn texto(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn argumentos_fora_da_lista_fechada_sao_recusados() {
        let ruins: Vec<Vec<&str>> = vec![
            vec![],
            vec!["aplicar", "hags", "-"],
            vec!["aplicar", "hags", "-", ID, "extra"],
            vec!["formatar", "hags", "-", ID],
            vec!["aplicar", "disco_c", "-", ID],
            vec!["aplicar", "hags; calc", "-", ID],
            vec!["aplicar", "hags", "2", ID],
            vec!["aplicar", "hags", "-", "../../x"],
            vec!["aplicar", "hags", "-", "0123456789ABCDEF0123456789ABCDEF"],
            vec!["aplicar", "hags", "-", &ID[..31]],
            vec!["desfazer", "hags", "-", ID],
            vec!["desfazer", "hags", "", ID],
            vec!["desfazer", "hags", "3", ID],
            vec!["desfazer", "hags", "-1", ID],
            vec!["desfazer", "hags", "+1", ID],
            vec!["desfazer", "hags", "1,1", ID],
            vec!["desfazer", "hags", "99999999999", ID],
            vec!["desfazer", "vbs_hvci", "1", ID],
            vec!["desfazer", "hags", "1 ", ID],
        ];
        for r in ruins {
            assert!(PedidoElevado::de_argumentos(&texto(&r)).is_err(), "{r:?}");
        }
    }

    #[test]
    fn construtores_tambem_recusam_valor_acima_do_maximo_e_id_ruim() {
        assert!(PedidoElevado::desfazer(ItemAvancado::Telemetria, vec![Some(4)], ID).is_err());
        assert!(PedidoElevado::desfazer(ItemAvancado::Telemetria, vec![Some(3)], ID).is_ok());
        assert!(PedidoElevado::aplicar(ItemAvancado::Hags, "x").is_err());
        assert!(PedidoElevado::aplicar(ItemAvancado::Hags, "").is_err());
    }

    #[test]
    fn script_do_powershell_usa_so_argumentos_seguros_e_escapa_o_caminho() {
        let p = PedidoElevado::desfazer(ItemAvancado::VbsHvci, vec![None, Some(1)], ID).unwrap();
        let s = montar_script("C:\\Arquivos de Programas\\OtimizaAi\\otimizaai.exe", &p.argumentos()).unwrap();
        assert!(s.contains("-Verb RunAs"));
        assert!(s.contains(&format!("-ArgumentList '--avancado-elevado desfazer vbs_hvci n,1 {ID}'")));
        assert!(!s.contains('"'), "sem aspas duplas: o Windows reescreve a linha de comando");
        // Aspa simples (e as tipográficas) no caminho são dobradas
        let s = montar_script("C:\\O'Brien\\a\u{2019}b.exe", &p.argumentos()).unwrap();
        assert!(s.contains("-FilePath 'C:\\O''Brien\\a\u{2019}\u{2019}b.exe'"));
        assert_eq!(escapar_aspas_simples("a'b"), "a''b");
    }

    #[test]
    fn script_recusa_argumento_com_injecao() {
        let ok = PedidoElevado::aplicar(ItemAvancado::Hags, ID).unwrap().argumentos();
        for ruim in ["x'; calc; '", "a b", "$(calc)", "a`b", "x\"y", "a;b", "A", "é"] {
            let mut a = ok.clone();
            a[2] = ruim.to_string();
            assert!(montar_script("C:\\a.exe", &a).is_err(), "{ruim:?}");
        }
        let mut sem_marca = ok.clone();
        sem_marca[0] = "-Command".into();
        assert!(montar_script("C:\\a.exe", &sem_marca).is_err());
        assert!(montar_script("", &ok).is_err());
        assert!(montar_script("a\nb", &ok).is_err());
    }

    #[test]
    fn saida_do_powershell_vira_negado_executado_ou_nao_iniciou() {
        assert_eq!(interpretar_saida(Some(223), ID), ResultadoElevacao::Negado);
        assert!(matches!(interpretar_saida(Some(1), ID), ResultadoElevacao::NaoIniciou(_)));
        assert!(matches!(interpretar_saida(None, ID), ResultadoElevacao::NaoIniciou(_)));
        apagar_resposta(ID);
        assert_eq!(interpretar_saida(Some(0), ID), ResultadoElevacao::Executado { erro: None });
    }

    #[test]
    fn resposta_vai_e_volta_pelo_arquivo_e_so_com_id_valido() {
        let id = "fedcba9876543210fedcba9876543210";
        gravar_resposta(id, &Err("acesso negado".into()));
        assert_eq!(ler_resposta(id), Some(Err("acesso negado".into())));
        assert_eq!(ler_resposta(id), None, "o arquivo é apagado ao ler");
        gravar_resposta(id, &Ok(()));
        assert_eq!(ler_resposta(id), Some(Ok(())));
        assert!(caminho_resposta("../x").is_none());
        assert_eq!(ler_resposta("../x"), None);
    }

    #[test]
    fn processo_elevado_so_reage_a_marca_e_sai_sem_abrir_janela() {
        let reg = RegistroFalso::default();
        assert_eq!(tratar_se_elevado(&texto(&["app.exe"]), &reg), None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", "--outra"]), &reg), None);
        assert_eq!(tratar_se_elevado(&texto(&["app.exe", MARCA_ELEVADO, "aplicar", "x"]), &reg), Some(2));
        assert_eq!(*reg.escritas.lock().unwrap(), 0);
        let id = "00000000000000000000000000000001";
        let a = texto(&["app.exe", MARCA_ELEVADO, "aplicar", "hags", "-", id]);
        assert_eq!(tratar_se_elevado(&a, &reg), Some(0));
        let hags = itens::definicao(ItemAvancado::Hags).entradas[0];
        assert_eq!(reg.valor(hags.caminho, hags.nome), Some(2));
        assert_eq!(ler_resposta(id), Some(Ok(())));
        *reg.falhar_escrita.lock().unwrap() = true;
        let a = texto(&["app.exe", MARCA_ELEVADO, "desfazer", "hags", "n", id]);
        assert_eq!(tratar_se_elevado(&a, &reg), Some(1));
        assert!(ler_resposta(id).unwrap().is_err());
    }

    #[test]
    fn executar_pedido_aplica_so_os_valores_da_definicao_e_desfaz_inclusive_chave_ausente() {
        let reg = RegistroFalso::default();
        let vbs = itens::definicao(ItemAvancado::VbsHvci);
        reg.definir(vbs.entradas[1].caminho, vbs.entradas[1].nome, 1);
        executar_pedido(&reg, &PedidoElevado::aplicar(ItemAvancado::VbsHvci, ID).unwrap()).unwrap();
        assert_eq!(itens::ler_item(&reg, vbs).unwrap(), vec![Some(0), Some(0)]);
        executar_pedido(&reg, &PedidoElevado::desfazer(ItemAvancado::VbsHvci, vec![None, Some(1)], ID).unwrap()).unwrap();
        assert_eq!(itens::ler_item(&reg, vbs).unwrap(), vec![None, Some(1)], "a chave que não existia foi apagada");
    }

    #[test]
    fn executar_pedido_recusa_item_indisponivel_e_pedido_incoerente_sem_escrever() {
        let reg = RegistroFalso::default();
        reg.definir("SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity", "Locked", 1);
        let e = executar_pedido(&reg, &PedidoElevado::aplicar(ItemAvancado::VbsHvci, ID).unwrap()).unwrap_err();
        assert!(e.contains("BIOS"));
        let incoerente = PedidoElevado { acao: Acao::Desfazer, item: ItemAvancado::Hags, anteriores: None, id: ID.into() };
        assert!(executar_pedido(&reg, &incoerente).is_err());
        let acima = PedidoElevado { acao: Acao::Desfazer, item: ItemAvancado::Hags, anteriores: Some(vec![Some(9)]), id: ID.into() };
        assert!(executar_pedido(&reg, &acima).is_err());
        assert_eq!(*reg.escritas.lock().unwrap(), 0);
    }

    #[test]
    fn falha_no_meio_devolve_o_que_ja_escreveu() {
        // Registro que falha na segunda escrita
        struct Falha2 {
            dentro: RegistroFalso,
        }
        impl RegistroMaquina for Falha2 {
            fn ler(&self, c: &str, n: &str) -> Result<Option<u32>, String> {
                self.dentro.ler(c, n)
            }
            fn escrever(&self, c: &str, n: &str, v: Option<u32>) -> Result<(), String> {
                if n == "EnableVirtualizationBasedSecurity" && v == Some(0) {
                    return Err("acesso negado".into());
                }
                self.dentro.escrever(c, n, v)
            }
        }
        let reg = Falha2 { dentro: RegistroFalso::default() };
        let vbs = itens::definicao(ItemAvancado::VbsHvci);
        reg.dentro.definir(vbs.entradas[0].caminho, vbs.entradas[0].nome, 1);
        assert!(executar_pedido(&reg, &PedidoElevado::aplicar(ItemAvancado::VbsHvci, ID).unwrap()).is_err());
        assert_eq!(itens::ler_item(&reg, vbs).unwrap(), vec![Some(1), None], "voltou ao que era");
    }

    #[test]
    fn elevador_falso_aprovado_escreve_e_negado_nao() {
        let reg = Arc::new(RegistroFalso::default());
        let hags = itens::definicao(ItemAvancado::Hags).entradas[0];
        let negado = ElevadorFalso::novo(reg.clone(), Comportamento::Negado);
        let p = PedidoElevado::aplicar(ItemAvancado::Hags, ID).unwrap();
        assert_eq!(negado.executar(&p), ResultadoElevacao::Negado);
        assert_eq!(reg.valor(hags.caminho, hags.nome), None);
        let ok = ElevadorFalso::novo(reg.clone(), Comportamento::Aprovado);
        assert_eq!(ok.executar(&p), ResultadoElevacao::Executado { erro: None });
        assert_eq!(reg.valor(hags.caminho, hags.nome), Some(2));
    }
}
