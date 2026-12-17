//! Liberar RAM (RN24, RN24a.4 a RN24a.6). A tela escolhe grupos da lista que o backend montou e
//! manda só PIDs; antes de fechar, cada PID é revalidado (ainda é o mesmo processo e não é
//! protegido). Fechar não tem Desfazer; "Reabrir" só reabre o que este app fechou.

use super::registro::{self, NovoFechado, ResultadoProcesso, travar};
use crate::historico::db::Db;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

// PREMISSA: espera de 3 s entre fechar e medir a RAM livre de novo (RN24a.4, D-044)
pub const ESPERA_SEGUNDOS: u64 = 3;
// PREMISSA: a lista mostra até 30 programas elegíveis e 15 protegidos, do maior consumo para o menor
const LIMITE_ELEGIVEIS: usize = 30;
const LIMITE_PROTEGIDOS: usize = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub pai: Option<u32>,
    pub nome: String,
    pub exe: Option<String>,
    /// Hora de início (segundos): junto com o PID, identifica o processo mesmo se o PID for reaproveitado
    pub inicio: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memoria {
    pub total: u64,
    /// RAM que o sistema consegue dar a um programa agora (inclui cache descartável)
    pub disponivel: u64,
    /// Parte da RAM que nem cache está usando
    pub livre: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroEncerrar {
    AcessoNegado,
    JaEncerrado,
    Outro(String),
}

pub trait Processos: Send + Sync {
    fn listar(&self) -> Result<Vec<Proc>, String>;
    fn memoria(&self) -> Result<Memoria, String>;
    /// Encerramento forçado (D-044). `inicio` evita matar um processo novo que herdou o PID
    fn encerrar(&self, pid: u32, inicio: u64) -> Result<(), ErroEncerrar>;
    fn esperar(&self, segundos: u64);
    /// Abre o programa de novo (só chamado depois de validar o caminho)
    fn abrir(&self, exe: &str) -> Result<(), String>;
}

// ---- Protegidos (RN24a.5): lista fixa e fechada ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protecao {
    Sistema,
    Antivirus,
    Anticheat,
    ProprioApp,
}

const NOMES_SISTEMA: &[&str] = &[
    // Windows
    "system", "system idle process", "registry", "memory compression", "secure system", "smss.exe", "csrss.exe",
    "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe", "svchost.exe", "dwm.exe", "explorer.exe",
    "fontdrvhost.exe", "sihost.exe", "taskhostw.exe", "ctfmon.exe", "searchhost.exe", "searchindexer.exe",
    "startmenuexperiencehost.exe", "shellexperiencehost.exe", "runtimebroker.exe", "textinputhost.exe", "audiodg.exe",
    "spoolsv.exe", "wudfhost.exe", "conhost.exe", "dllhost.exe", "wmiprvse.exe",
    // macOS
    "kernel_task", "launchd", "windowserver", "loginwindow", "finder", "dock", "systemuiserver", "controlcenter",
    "notificationcenter", "mds", "mds_stores", "mdworker", "coreaudiod", "cfprefsd", "distnoted", "useragent",
    "usereventagent", "universalaccessd", "bluetoothd", "powerd", "logd", "syslogd", "configd", "securityd", "trustd",
    "opendirectoryd", "windowmanager", "airportd", "wifivelocityd", "corespeechd", "diskarbitrationd", "fseventsd",
    "hidd", "watchdogd", "kextd", "coreservicesd", "lsd", "pboard", "sharingd",
];

const NOMES_ANTIVIRUS: &[&str] = &[
    "msmpeng.exe", "nissrv.exe", "mpdefendercoreservice.exe", "securityhealthservice.exe", "securityhealthsystray.exe",
    "msmpsvc.exe", "mbam.exe", "mbamservice.exe", "mbamtray.exe", "avastsvc.exe", "avastui.exe", "avgsvc.exe", "avgui.exe",
    "bdagent.exe", "bdservicehost.exe", "vsserv.exe", "mcshield.exe", "mfemms.exe", "ekrn.exe", "egui.exe", "avp.exe",
    "avpui.exe", "nsservice.exe", "ccsvchst.exe", "savservice.exe", "sophosui.exe", "hmpalert.exe", "csfalconservice.exe",
    "csfalconcontainer.exe", "sentinelagent.exe", "sentinelservicehost.exe", "wrsa.exe", "xprotect", "xprotectservice",
    "xprotectremediator", "syspolicyd", "endpointsecurityd", "falcond", "sentineld",
];

const NOMES_ANTICHEAT: &[&str] = &[
    "easyanticheat.exe", "easyanticheat_eos.exe", "easyanticheat_launcher.exe", "beservice.exe", "beservice_x64.exe",
    "vgc.exe", "vgtray.exe", "faceit.exe", "faceitservice.exe", "xhunter1.exe", "gameguard.des", "npggnt.des",
];

/// Pedaços de nome que marcam anticheat mesmo fora da lista exata (protege mais)
const TRECHOS_ANTICHEAT: &[&str] = &["anticheat", "anti-cheat", "battleye", "easyanticheat", "gameguard", "xigncode"];

const TRECHOS_ANTIVIRUS_NO_CAMINHO: &[&str] = &["/windows defender/", "/windows security/"];

/// Raízes de programas do sistema, em minúsculas e com `/`
pub fn raizes_sistema(so: super::tipos::So) -> Vec<String> {
    use super::tipos::So;
    match so {
        So::Windows => {
            let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
            vec![format!("{}/", normalizar(&raiz).trim_end_matches('/'))]
        }
        _ => ["/system/", "/usr/bin/", "/usr/sbin/", "/usr/libexec/", "/usr/lib/", "/bin/", "/sbin/", "/library/apple/", "/lib/"]
            .map(String::from)
            .to_vec(),
    }
}

fn normalizar(caminho: &str) -> String {
    caminho.replace('\\', "/").to_lowercase()
}

pub struct ContextoProtecao {
    pub proprio_pid: u32,
    pub raizes_sistema: Vec<String>,
}

/// Processos do próprio app: o PID dele e tudo que descende dele (as janelas do WebView2 são filhas)
fn do_proprio_app(procs: &[Proc], proprio_pid: u32) -> HashSet<u32> {
    let pais: HashMap<u32, Option<u32>> = procs.iter().map(|p| (p.pid, p.pai)).collect();
    let mut proprios = HashSet::from([proprio_pid]);
    for p in procs {
        let mut atual = p.pai;
        // Limite de 64 saltos: protege contra ciclo de PIDs reaproveitados
        for _ in 0..64 {
            match atual {
                Some(a) if a == proprio_pid => {
                    proprios.insert(p.pid);
                    break;
                }
                Some(a) => atual = pais.get(&a).copied().flatten(),
                None => break,
            }
        }
    }
    proprios
}

/// Protegido? Sem caminho legível (acesso negado ao processo) conta como sistema: se não dá para
/// provar que é um programa comum, não entra na lista de fechar.
pub fn protecao(p: &Proc, proprios: &HashSet<u32>, ctx: &ContextoProtecao) -> Option<Protecao> {
    let nome = p.nome.to_lowercase();
    let caminho = p.exe.as_deref().map(normalizar);
    if proprios.contains(&p.pid) || nome.contains("otimizaai") {
        return Some(Protecao::ProprioApp);
    }
    if NOMES_ANTICHEAT.contains(&nome.as_str()) || TRECHOS_ANTICHEAT.iter().any(|t| nome.contains(t)) {
        return Some(Protecao::Anticheat);
    }
    let no_caminho = |trechos: &[&str]| caminho.as_deref().is_some_and(|c| trechos.iter().any(|t| c.contains(t)));
    if NOMES_ANTIVIRUS.contains(&nome.as_str()) || no_caminho(TRECHOS_ANTIVIRUS_NO_CAMINHO) {
        return Some(Protecao::Antivirus);
    }
    if NOMES_SISTEMA.contains(&nome.as_str())
        || p.pid <= 4
        || caminho.as_deref().is_none_or(|c| ctx.raizes_sistema.iter().any(|r| c.starts_with(r.as_str())))
    {
        return Some(Protecao::Sistema);
    }
    None
}

// ---- Lista ----

#[derive(Debug, Clone, Serialize)]
pub struct GrupoProcesso {
    pub nome: String,
    /// Nome para mostrar (sem `.exe`)
    pub nome_exibicao: String,
    pub exe: Option<String>,
    /// Todos os PIDs do grupo: é o que a tela devolve ao fechar
    pub pids: Vec<u32>,
    pub processos: usize,
    pub bytes: u64,
    pub protegido: Option<Protecao>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListaRam {
    pub gerado_em: i64,
    /// RAM livre medida agora: o "antes" da tela
    pub livre_bytes: u64,
    pub total_bytes: u64,
    pub elegiveis: usize,
    /// Elegíveis primeiro (maior consumo antes), depois os protegidos
    pub grupos: Vec<GrupoProcesso>,
}

/// O que o backend viu de cada PID na última lista: a base da revalidação
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visto {
    pub nome: String,
    pub exe: Option<String>,
    pub inicio: u64,
}

pub type Visao = HashMap<u32, Visto>;

fn nome_exibicao(nome: &str) -> String {
    let minusculo = nome.to_lowercase();
    if minusculo.ends_with(".exe") { nome[..nome.len() - 4].to_string() } else { nome.to_string() }
}

pub fn visao(procs: &[Proc]) -> Visao {
    procs
        .iter()
        .map(|p| (p.pid, Visto { nome: p.nome.clone(), exe: p.exe.clone(), inicio: p.inicio }))
        .collect()
}

pub fn montar_lista(procs: &[Proc], mem: Memoria, ctx: &ContextoProtecao, agora: i64) -> ListaRam {
    let proprios = do_proprio_app(procs, ctx.proprio_pid);
    let mut grupos: Vec<GrupoProcesso> = Vec::new();
    for p in procs {
        let prot = protecao(p, &proprios, ctx);
        match grupos.iter_mut().find(|g| g.nome == p.nome && g.exe == p.exe && g.protegido == prot) {
            Some(g) => {
                g.pids.push(p.pid);
                g.processos += 1;
                g.bytes += p.bytes;
            }
            None => grupos.push(GrupoProcesso {
                nome: p.nome.clone(),
                nome_exibicao: nome_exibicao(&p.nome),
                exe: p.exe.clone(),
                pids: vec![p.pid],
                processos: 1,
                bytes: p.bytes,
                protegido: prot,
            }),
        }
    }
    grupos.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.nome.cmp(&b.nome)));
    let (mut elegiveis, mut protegidos): (Vec<_>, Vec<_>) = grupos.into_iter().partition(|g| g.protegido.is_none());
    elegiveis.truncate(LIMITE_ELEGIVEIS);
    protegidos.truncate(LIMITE_PROTEGIDOS);
    let n = elegiveis.len();
    elegiveis.append(&mut protegidos);
    ListaRam { gerado_em: agora, livre_bytes: mem.disponivel, total_bytes: mem.total, elegiveis: n, grupos: elegiveis }
}

/// Lê o sistema e monta a lista. `Err` = não deu para ler (quadro E6); lista vazia com `Ok` = nada a fechar (E1)
pub fn listar(proc: &dyn Processos, ctx: &ContextoProtecao, agora: i64) -> Result<(ListaRam, Visao), String> {
    let procs = proc.listar()?;
    let mem = proc.memoria()?;
    Ok((montar_lista(&procs, mem, ctx, agora), visao(&procs)))
}

/// Só a lista, sem a visão: quem chama não consegue gravar estado (D-072, Diagnóstico)
pub fn consultar(proc: &dyn Processos, ctx: &ContextoProtecao, agora: i64) -> Result<ListaRam, String> {
    listar(proc, ctx, agora).map(|(lista, _)| lista)
}

// ---- Fechar ----

/// Em que ponto está um fechamento (quadro E4): a tela consulta enquanto o command principal roda
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "fase", rename_all = "snake_case")]
pub enum Fase {
    Ocioso,
    Fechando { enviados: usize, total: usize },
    Esperando { restantes_s: u64 },
    Medindo,
}

fn definir_fase(fase: &Mutex<Fase>, nova: Fase) {
    *fase.lock().unwrap_or_else(|e| e.into_inner()) = nova;
}

/// Volta a `Ocioso` ao sair, mesmo com erro no meio
struct VoltarOcioso<'a>(&'a Mutex<Fase>);
impl Drop for VoltarOcioso<'_> {
    fn drop(&mut self) {
        definir_fase(self.0, Fase::Ocioso);
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemResultado {
    pub item_id: Option<i64>,
    pub pid: u32,
    pub nome: String,
    pub nome_exibicao: String,
    pub exe: Option<String>,
    pub bytes: u64,
    pub resultado: ResultadoProcesso,
    pub motivo: Option<String>,
    /// Item para "Reabrir": só no primeiro fechado de cada programa (não abre 12 Chromes)
    pub reabrir_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultadoFechamento {
    pub fechamento_id: i64,
    pub livre_antes: u64,
    /// `None` se a segunda medição falhou: a tela não inventa um valor
    pub livre_depois: Option<u64>,
    pub fechados: usize,
    pub itens: Vec<ItemResultado>,
}

pub struct ContextoFechar<'a> {
    pub proc: &'a dyn Processos,
    pub db: &'a Mutex<Db>,
    pub fase: &'a Mutex<Fase>,
    pub protecao: &'a ContextoProtecao,
    pub agora: i64,
}

fn erro_db(e: rusqlite::Error) -> String {
    format!("Não foi possível gravar o registro: {e}")
}

/// Fecha só os PIDs que passam na revalidação. Mede a RAM livre antes, grava o registro, encerra,
/// espera 3 s e mede de novo. Nenhum PID fora da última lista é aceito.
pub fn fechar(ctx: &ContextoFechar, vistos: &Visao, pids: &[u32]) -> Result<ResultadoFechamento, String> {
    let mut unicos: Vec<u32> = Vec::new();
    for p in pids {
        if !unicos.contains(p) {
            unicos.push(*p);
        }
    }
    if unicos.is_empty() {
        return Err("Nenhum programa escolhido.".into());
    }
    let _ocioso = VoltarOcioso(ctx.fase);
    let atuais = ctx.proc.listar().map_err(|e| format!("Não foi possível ler os processos: {e}"))?;
    let livre_antes = ctx.proc.memoria().map_err(|e| format!("Não foi possível medir a RAM: {e}"))?.disponivel;
    let proprios = do_proprio_app(&atuais, ctx.protecao.proprio_pid);

    // Decide cada PID antes de gravar ou matar qualquer coisa
    enum Decisao {
        Fechar(Proc),
        Nao(ResultadoProcesso, String, Visto),
    }
    let mut decisoes: Vec<(u32, Decisao)> = Vec::new();
    for pid in &unicos {
        let Some(visto) = vistos.get(pid) else {
            return Err("Um dos programas não estava na lista. Atualize a lista e escolha de novo.".into());
        };
        let d = match atuais.iter().find(|p| p.pid == *pid) {
            None => Decisao::Nao(ResultadoProcesso::JaEncerrado, "Já tinha sido encerrado".into(), visto.clone()),
            Some(p) if p.nome != visto.nome || p.exe != visto.exe || p.inicio != visto.inicio => {
                Decisao::Nao(ResultadoProcesso::JaEncerrado, "O programa original já tinha sido encerrado".into(), visto.clone())
            }
            Some(p) if protecao(p, &proprios, ctx.protecao).is_some() => {
                Decisao::Nao(ResultadoProcesso::Protegido, "Protegido: nunca é fechado".into(), visto.clone())
            }
            Some(p) => Decisao::Fechar(p.clone()),
        };
        decisoes.push((*pid, d));
    }

    let novos: Vec<NovoFechado> = decisoes
        .iter()
        .map(|(pid, d)| match d {
            Decisao::Fechar(p) => NovoFechado { pid: *pid, nome: &p.nome, exe: p.exe.as_deref(), bytes: p.bytes },
            Decisao::Nao(_, _, v) => NovoFechado { pid: *pid, nome: &v.nome, exe: v.exe.as_deref(), bytes: 0 },
        })
        .collect();
    let (fechamento_id, ids) =
        registro::iniciar_fechamento(&travar(ctx.db), ctx.agora, livre_antes, &novos).map_err(erro_db)?;

    let total = decisoes.iter().filter(|(_, d)| matches!(d, Decisao::Fechar(_))).count();
    let mut itens: Vec<ItemResultado> = Vec::new();
    let mut enviados = 0;
    definir_fase(ctx.fase, Fase::Fechando { enviados, total });
    for ((pid, d), item_id) in decisoes.into_iter().zip(ids) {
        let (resultado, motivo, nome, exe, bytes) = match d {
            Decisao::Nao(r, m, v) => (r, Some(m), v.nome, v.exe, 0),
            Decisao::Fechar(p) => {
                let (r, m) = match ctx.proc.encerrar(pid, p.inicio) {
                    Ok(()) => (ResultadoProcesso::Fechado, None),
                    Err(ErroEncerrar::AcessoNegado) => {
                        (ResultadoProcesso::AcessoNegado, Some("O sistema negou o encerramento. Nada foi alterado nele.".to_string()))
                    }
                    Err(ErroEncerrar::JaEncerrado) => (ResultadoProcesso::JaEncerrado, Some("Já tinha sido encerrado".to_string())),
                    Err(ErroEncerrar::Outro(e)) => (ResultadoProcesso::Falhou, Some(e)),
                };
                enviados += 1;
                definir_fase(ctx.fase, Fase::Fechando { enviados, total });
                (r, m, p.nome, p.exe, p.bytes)
            }
        };
        // Erro de banco aqui não pode abortar: processos já foram encerrados e o resultado precisa chegar à tela
        if let Err(e) = registro::marcar_item_fechado(&travar(ctx.db), item_id, resultado, motivo.as_deref()) {
            eprintln!("Não foi possível gravar o resultado do item {item_id}: {e}");
        }
        itens.push(ItemResultado {
            item_id: Some(item_id),
            pid,
            nome_exibicao: nome_exibicao(&nome),
            nome,
            exe,
            bytes,
            resultado,
            motivo,
            reabrir_id: None,
        });
    }

    if total > 0 {
        for restante in (1..=ESPERA_SEGUNDOS).rev() {
            definir_fase(ctx.fase, Fase::Esperando { restantes_s: restante });
            ctx.proc.esperar(1);
        }
    }
    definir_fase(ctx.fase, Fase::Medindo);
    let livre_depois = ctx.proc.memoria().ok().map(|m| m.disponivel);

    // Confere de verdade: o que o sistema aceitou encerrar mas continua na lista não conta como fechado
    if let Ok(depois) = ctx.proc.listar() {
        for i in itens.iter_mut().filter(|i| i.resultado == ResultadoProcesso::Fechado) {
            let continua = depois.iter().any(|p| p.pid == i.pid && p.nome == i.nome);
            if continua {
                i.resultado = ResultadoProcesso::Falhou;
                i.motivo = Some("O programa continua aberto".into());
                if let Some(id) = i.item_id {
                    let _ = registro::marcar_item_fechado(&travar(ctx.db), id, i.resultado, i.motivo.as_deref());
                }
            }
        }
    }
    registro::concluir_fechamento(&travar(ctx.db), fechamento_id, livre_depois).map_err(erro_db)?;

    // Reabrir: um item por programa fechado
    let mut ja_com_reabrir: HashSet<Option<String>> = HashSet::new();
    for i in itens.iter_mut().filter(|i| i.resultado == ResultadoProcesso::Fechado && i.exe.is_some()) {
        if ja_com_reabrir.insert(i.exe.clone()) {
            i.reabrir_id = i.item_id;
        }
    }
    let fechados = itens.iter().filter(|i| i.resultado == ResultadoProcesso::Fechado).count();
    Ok(ResultadoFechamento { fechamento_id, livre_antes, livre_depois, fechados, itens })
}

/// Reabre um programa que ESTE app fechou: o id é de um item do registro com resultado `fechado`,
/// ainda não reaberto; o caminho precisa existir e continuar não protegido.
pub fn reabrir(proc: &dyn Processos, db: &Mutex<Db>, ctx: &ContextoProtecao, item_id: i64) -> Result<(), String> {
    let item = registro::item_fechado(&travar(db), item_id)
        .map_err(erro_db)?
        .ok_or("Esse fechamento não existe mais (o app guarda por 30 dias).")?;
    if item.resultado != ResultadoProcesso::Fechado {
        return Err("Só dá para reabrir o que o OtimizaAí fechou.".into());
    }
    if item.reaberto {
        return Err("Esse programa já foi reaberto.".into());
    }
    let exe = item.exe.ok_or("O caminho do programa não foi guardado.")?;
    if !Path::new(&exe).is_absolute() || !Path::new(&exe).is_file() {
        return Err("O programa não está mais nesse caminho.".into());
    }
    // PID alto de propósito: `protecao` trata PID até 4 como sistema, e aqui só o caminho e o nome importam
    let amostra = Proc { pid: u32::MAX, pai: None, nome: item.nome, exe: Some(exe.clone()), inicio: 0, bytes: 0 };
    if protecao(&amostra, &HashSet::new(), ctx).is_some() {
        return Err("Esse programa é protegido e não é aberto por aqui.".into());
    }
    proc.abrir(&exe).map_err(|e| format!("Não foi possível abrir o programa: {e}"))?;
    registro::marcar_reaberto(&travar(db), item_id).map_err(erro_db)?;
    Ok(())
}

// ---- Diagnóstico (só leitura) ----

#[derive(Debug, Clone, Serialize)]
pub struct Consumidor {
    pub nome_exibicao: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostico {
    pub total_bytes: u64,
    pub em_uso_bytes: u64,
    pub livre_bytes: u64,
    /// `None` quando o sistema não separa o cache
    pub cache_bytes: Option<u64>,
    pub maiores: Vec<Consumidor>,
}

pub fn diagnostico(proc: &dyn Processos, ctx: &ContextoProtecao) -> Result<Diagnostico, String> {
    let procs = proc.listar()?;
    let mem = proc.memoria()?;
    let lista = montar_lista(&procs, mem, ctx, 0);
    // PREMISSA: livre = memória disponível (o que um programa novo consegue pegar); em uso = total
    // menos isso; cache = disponível menos o realmente livre
    Ok(Diagnostico {
        total_bytes: mem.total,
        em_uso_bytes: mem.total.saturating_sub(mem.disponivel),
        livre_bytes: mem.disponivel,
        cache_bytes: (mem.disponivel > mem.livre).then(|| mem.disponivel - mem.livre),
        maiores: lista
            .grupos
            .iter()
            .filter(|g| g.protegido.is_none())
            .take(3)
            .map(|g| Consumidor { nome_exibicao: g.nome_exibicao.clone(), bytes: g.bytes })
            .collect(),
    })
}

// ---- Sistema real (sysinfo) ----

pub struct ProcessosSysinfo;

fn proc_de(pid: &sysinfo::Pid, p: &sysinfo::Process) -> Proc {
    Proc {
        pid: pid.as_u32(),
        pai: p.parent().map(|x| x.as_u32()),
        nome: p.name().to_string_lossy().into_owned(),
        exe: p.exe().map(|e| e.to_string_lossy().into_owned()),
        inicio: p.start_time(),
        bytes: p.memory(),
    }
}

impl Processos for ProcessosSysinfo {
    fn listar(&self) -> Result<Vec<Proc>, String> {
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let procs: Vec<Proc> = sys.processes().iter().map(|(pid, p)| proc_de(pid, p)).collect();
        if procs.is_empty() {
            return Err("O sistema não devolveu nenhum processo.".into());
        }
        Ok(procs)
    }

    fn memoria(&self) -> Result<Memoria, String> {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        if sys.total_memory() == 0 {
            return Err("O sistema não informou a memória.".into());
        }
        Ok(Memoria { total: sys.total_memory(), disponivel: sys.available_memory(), livre: sys.free_memory() })
    }

    fn encerrar(&self, pid: u32, inicio: u64) -> Result<(), ErroEncerrar> {
        let alvo = sysinfo::Pid::from_u32(pid);
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[alvo]), true);
        let Some(p) = sys.process(alvo) else { return Err(ErroEncerrar::JaEncerrado) };
        if p.start_time() != inicio {
            return Err(ErroEncerrar::JaEncerrado);
        }
        if p.kill() {
            return Ok(());
        }
        // PREMISSA: o `kill` do sysinfo só devolve falso e não diz o motivo; se o processo
        // continua vivo, tratamos como acesso negado
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[alvo]), true);
        if sys.process(alvo).is_some() { Err(ErroEncerrar::AcessoNegado) } else { Err(ErroEncerrar::JaEncerrado) }
    }

    fn esperar(&self, segundos: u64) {
        std::thread::sleep(std::time::Duration::from_secs(segundos));
    }

    fn abrir(&self, exe: &str) -> Result<(), String> {
        let mut cmd = match bundle_do_exe(exe) {
            // macOS: abre o .app, que é o que o usuário abriria
            Some(app) => {
                let mut c = std::process::Command::new("open");
                c.arg(app);
                c
            }
            None => std::process::Command::new(exe),
        };
        cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// `/Applications/Foo.app/Contents/MacOS/foo` -> `/Applications/Foo.app`
pub fn bundle_do_exe(exe: &str) -> Option<String> {
    let i = exe.find(".app/")?;
    Some(exe[..i + 4].to_string())
}

#[cfg(test)]
mod tests {
    use super::super::ajustes::teste::db;
    use super::*;
    use std::collections::VecDeque;

    pub const MB: u64 = 1024 * 1024;

    pub fn proc(pid: u32, nome: &str, exe: &str, mb: u64) -> Proc {
        Proc { pid, pai: Some(1), nome: nome.into(), exe: Some(exe.into()), inicio: 1000 + pid as u64, bytes: mb * MB }
    }

    #[derive(Default)]
    struct Falso {
        procs: Mutex<Vec<Proc>>,
        livres: Mutex<VecDeque<u64>>,
        negar: Mutex<HashSet<u32>>,
        teimosos: Mutex<HashSet<u32>>,
        encerrados: Mutex<Vec<u32>>,
        esperas: Mutex<Vec<u64>>,
        abertos: Mutex<Vec<String>>,
        falhar_listar: Mutex<bool>,
    }

    impl Falso {
        fn com(procs: Vec<Proc>, livres: &[u64]) -> Self {
            let f = Falso::default();
            *f.procs.lock().unwrap() = procs;
            *f.livres.lock().unwrap() = livres.iter().map(|m| m * MB).collect();
            f
        }
    }

    impl Processos for Falso {
        fn listar(&self) -> Result<Vec<Proc>, String> {
            if *self.falhar_listar.lock().unwrap() {
                return Err("recusado".into());
            }
            Ok(self.procs.lock().unwrap().clone())
        }
        fn memoria(&self) -> Result<Memoria, String> {
            let l = self.livres.lock().unwrap().pop_front().ok_or("sem medida")?;
            Ok(Memoria { total: 16 * 1024 * MB, disponivel: l, livre: l / 2 })
        }
        fn encerrar(&self, pid: u32, inicio: u64) -> Result<(), ErroEncerrar> {
            let mut procs = self.procs.lock().unwrap();
            let Some(i) = procs.iter().position(|p| p.pid == pid && p.inicio == inicio) else {
                return Err(ErroEncerrar::JaEncerrado);
            };
            if self.negar.lock().unwrap().contains(&pid) {
                return Err(ErroEncerrar::AcessoNegado);
            }
            self.encerrados.lock().unwrap().push(pid);
            if !self.teimosos.lock().unwrap().contains(&pid) {
                procs.remove(i);
            }
            Ok(())
        }
        fn esperar(&self, s: u64) {
            self.esperas.lock().unwrap().push(s);
        }
        fn abrir(&self, exe: &str) -> Result<(), String> {
            self.abertos.lock().unwrap().push(exe.into());
            Ok(())
        }
    }

    fn ctx_prot() -> ContextoProtecao {
        ContextoProtecao { proprio_pid: 500, raizes_sistema: vec!["c:/windows/".into()] }
    }

    fn cenario() -> Vec<Proc> {
        let mut v = vec![
            proc(10, "chrome.exe", "C:\\Program Files\\Google\\chrome.exe", 300),
            proc(11, "chrome.exe", "C:\\Program Files\\Google\\chrome.exe", 200),
            proc(12, "Discord.exe", "C:\\Users\\x\\Discord.exe", 800),
            proc(20, "MsMpEng.exe", "C:\\ProgramData\\Microsoft\\Windows Defender\\MsMpEng.exe", 280),
            proc(21, "EasyAntiCheat.exe", "C:\\Games\\EasyAntiCheat.exe", 95),
            proc(22, "dwm.exe", "C:\\Windows\\System32\\dwm.exe", 210),
            proc(500, "otimizaai.exe", "C:\\Apps\\otimizaai.exe", 88),
            proc(600, "msedgewebview2.exe", "C:\\Windows\\System32\\msedgewebview2.exe", 60),
        ];
        v[7].pai = Some(500);
        v
    }

    fn protegidos(procs: &[Proc]) -> Vec<(u32, Option<Protecao>)> {
        let proprios = do_proprio_app(procs, 500);
        procs.iter().map(|p| (p.pid, protecao(p, &proprios, &ctx_prot()))).collect()
    }

    #[test]
    fn lista_fixa_de_protegidos_cobre_sistema_antivirus_anticheat_e_o_proprio_app() {
        let r = protegidos(&cenario());
        let de = |pid| r.iter().find(|(p, _)| *p == pid).unwrap().1;
        assert_eq!(de(10), None);
        assert_eq!(de(12), None);
        assert_eq!(de(20), Some(Protecao::Antivirus));
        assert_eq!(de(21), Some(Protecao::Anticheat));
        assert_eq!(de(22), Some(Protecao::Sistema));
        assert_eq!(de(500), Some(Protecao::ProprioApp));
        assert_eq!(de(600), Some(Protecao::ProprioApp), "filho do app (WebView) é do app, mesmo estando na pasta do Windows");
    }

    #[test]
    fn nome_nao_confunde_maiusculas_e_trechos_de_anticheat_valem() {
        let mut v = vec![proc(30, "BEService.EXE", "C:\\x\\a.exe", 1), proc(31, "MeuJogo_AntiCheat_Helper.exe", "C:\\x\\b.exe", 1)];
        v.push(proc(32, "SVCHOST.EXE", "C:\\x\\c.exe", 1));
        let r = protegidos(&v);
        assert_eq!(r[0].1, Some(Protecao::Anticheat));
        assert_eq!(r[1].1, Some(Protecao::Anticheat));
        assert_eq!(r[2].1, Some(Protecao::Sistema));
    }

    #[test]
    fn sem_caminho_legivel_ou_pid_baixo_conta_como_sistema() {
        let mut sem_exe = proc(40, "algo.exe", "x", 1);
        sem_exe.exe = None;
        let baixo = proc(4, "qualquer", "C:\\x\\q.exe", 1);
        let r = protegidos(&[sem_exe, baixo]);
        assert_eq!(r[0].1, Some(Protecao::Sistema));
        assert_eq!(r[1].1, Some(Protecao::Sistema));
    }

    #[test]
    fn mac_protege_pelos_caminhos_do_sistema() {
        let ctx = ContextoProtecao { proprio_pid: 500, raizes_sistema: raizes_sistema(super::super::tipos::So::MacOs) };
        let v = vec![
            proc(50, "Spotify", "/Applications/Spotify.app/Contents/MacOS/Spotify", 400),
            proc(51, "Safari", "/System/Cryptexes/App/Applications/Safari.app/Contents/MacOS/Safari", 400),
            proc(52, "mds_stores", "/System/Library/x", 1),
            proc(53, "cfprefsd", "/usr/sbin/cfprefsd", 1),
        ];
        let proprios = do_proprio_app(&v, 500);
        let r: Vec<_> = v.iter().map(|p| protecao(p, &proprios, &ctx)).collect();
        assert_eq!(r, vec![None, Some(Protecao::Sistema), Some(Protecao::Sistema), Some(Protecao::Sistema)]);
    }

    #[test]
    fn lista_agrupa_ordena_e_separa_protegidos() {
        let mem = Memoria { total: 16 * 1024 * MB, disponivel: 4800 * MB, livre: 1000 * MB };
        let l = montar_lista(&cenario(), mem, &ctx_prot(), 77);
        assert_eq!(l.elegiveis, 2);
        assert_eq!(l.livre_bytes, 4800 * MB);
        let nomes: Vec<_> = l.grupos.iter().map(|g| g.nome_exibicao.as_str()).collect();
        assert_eq!(&nomes[..2], ["Discord", "chrome"], "elegíveis primeiro, maior consumo antes");
        assert!(l.grupos[2..].iter().all(|g| g.protegido.is_some()));
        let chrome = &l.grupos[1];
        assert_eq!((chrome.processos, chrome.bytes, chrome.pids.clone()), (2, 500 * MB, vec![10, 11]));
    }

    #[test]
    fn lista_vazia_de_elegiveis_e_diferente_de_erro_de_leitura() {
        let f = Falso::com(vec![proc(22, "dwm.exe", "C:\\Windows\\dwm.exe", 10)], &[100, 100]);
        let (l, _) = listar(&f, &ctx_prot(), 1).unwrap();
        assert_eq!(l.elegiveis, 0);
        assert_eq!(l.grupos.len(), 1);
        *f.falhar_listar.lock().unwrap() = true;
        let e = listar(&f, &ctx_prot(), 1).unwrap_err();
        assert!(e.contains("recusado"));
    }

    #[test]
    fn lista_respeita_os_limites() {
        let procs: Vec<Proc> = (0..40).map(|i| proc(1000 + i, &format!("app{i}.exe"), &format!("C:\\a\\app{i}.exe"), 10 + i as u64)).collect();
        let mem = Memoria { total: 1, disponivel: 1, livre: 1 };
        let l = montar_lista(&procs, mem, &ctx_prot(), 0);
        assert_eq!((l.elegiveis, l.grupos.len()), (LIMITE_ELEGIVEIS, LIMITE_ELEGIVEIS));
        assert_eq!(l.grupos[0].nome, "app39.exe");
    }

    fn rodar(f: &Falso, pids: &[u32]) -> (Result<ResultadoFechamento, String>, Mutex<Db>, Mutex<Fase>) {
        let (db, fase) = (db(), Mutex::new(Fase::Ocioso));
        let vistos = visao(&f.procs.lock().unwrap());
        let ctx = ContextoFechar { proc: f, db: &db, fase: &fase, protecao: &ctx_prot(), agora: 1000 };
        (fechar(&ctx, &vistos, pids), db, fase)
    }

    #[test]
    fn fecha_mede_antes_e_depois_espera_3_s_e_registra() {
        let f = Falso::com(cenario(), &[4800, 6100]);
        let (r, db, fase) = rodar(&f, &[10, 11, 12]);
        let r = r.unwrap();
        assert_eq!((r.livre_antes, r.livre_depois), (4800 * MB, Some(6100 * MB)));
        assert_eq!(r.fechados, 3);
        assert_eq!(*f.esperas.lock().unwrap(), vec![1, 1, 1], "3 s no total");
        assert_eq!(f.encerrados.lock().unwrap().len(), 3);
        assert_eq!(*fase.lock().unwrap(), Fase::Ocioso);
        let h = registro::historico_fechamentos(&travar(&db), 1000).unwrap();
        assert_eq!((h[0].livre_antes, h[0].livre_depois), (4800 * MB, Some(6100 * MB)));
        assert!(h[0].itens.iter().all(|i| i.resultado == ResultadoProcesso::Fechado));
    }

    #[test]
    fn protegido_nunca_e_encerrado_mesmo_que_a_tela_mande_o_pid() {
        let f = Falso::com(cenario(), &[4800, 4800]);
        let (r, ..) = rodar(&f, &[20, 21, 22, 500, 600, 12]);
        let r = r.unwrap();
        let por_pid = |pid| r.itens.iter().find(|i| i.pid == pid).unwrap().resultado;
        for pid in [20, 21, 22, 500, 600] {
            assert_eq!(por_pid(pid), ResultadoProcesso::Protegido, "pid {pid}");
        }
        assert_eq!(por_pid(12), ResultadoProcesso::Fechado);
        assert_eq!(*f.encerrados.lock().unwrap(), vec![12]);
    }

    #[test]
    fn pid_fora_da_ultima_lista_recusa_tudo_sem_matar_ninguem() {
        let f = Falso::com(cenario(), &[4800, 4800]);
        let (r, db, _) = rodar(&f, &[12, 9999]);
        assert!(r.unwrap_err().contains("Atualize a lista"));
        assert!(f.encerrados.lock().unwrap().is_empty());
        assert!(registro::historico_fechamentos(&travar(&db), 1000).unwrap().is_empty());
        let (r, ..) = rodar(&f, &[]);
        assert!(r.is_err());
    }

    #[test]
    fn revalida_pid_reaproveitado_e_processo_que_sumiu() {
        let f = Falso::com(cenario(), &[4800, 4800]);
        let vistos = visao(&f.procs.lock().unwrap());
        // Entre a lista e o fechamento: o 12 morreu e o PID 10 virou outro programa
        f.procs.lock().unwrap().retain(|p| p.pid != 12);
        for p in f.procs.lock().unwrap().iter_mut().filter(|p| p.pid == 10) {
            p.nome = "outro.exe".into();
            p.inicio += 5;
        }
        let (db, fase) = (db(), Mutex::new(Fase::Ocioso));
        let ctx = ContextoFechar { proc: &f, db: &db, fase: &fase, protecao: &ctx_prot(), agora: 1 };
        let r = fechar(&ctx, &vistos, &[10, 12, 11]).unwrap();
        let por_pid = |pid| r.itens.iter().find(|i| i.pid == pid).unwrap().resultado;
        assert_eq!(por_pid(10), ResultadoProcesso::JaEncerrado);
        assert_eq!(por_pid(12), ResultadoProcesso::JaEncerrado);
        assert_eq!(por_pid(11), ResultadoProcesso::Fechado);
        assert_eq!(*f.encerrados.lock().unwrap(), vec![11]);
    }

    #[test]
    fn acesso_negado_e_falha_de_um_nao_param_os_outros() {
        let f = Falso::com(cenario(), &[4800, 5000]);
        f.negar.lock().unwrap().insert(10);
        let (r, ..) = rodar(&f, &[10, 12]);
        let r = r.unwrap();
        assert_eq!(r.itens[0].resultado, ResultadoProcesso::AcessoNegado);
        assert!(r.itens[0].motivo.as_deref().unwrap().contains("negou"));
        assert_eq!(r.itens[1].resultado, ResultadoProcesso::Fechado);
        assert_eq!(r.fechados, 1);
        assert!(r.itens[0].reabrir_id.is_none(), "reabrir só onde fechou");
    }

    #[test]
    fn processo_que_aceita_o_kill_mas_continua_vivo_nao_conta_como_fechado() {
        let f = Falso::com(cenario(), &[4800, 4800]);
        f.teimosos.lock().unwrap().insert(12);
        let (r, db, _) = rodar(&f, &[12]);
        let r = r.unwrap();
        assert_eq!(r.itens[0].resultado, ResultadoProcesso::Falhou);
        let h = registro::historico_fechamentos(&travar(&db), 1000).unwrap();
        assert_eq!(h[0].itens[0].resultado, ResultadoProcesso::Falhou);
    }

    #[test]
    fn segunda_medida_que_falha_nao_inventa_valor() {
        let f = Falso::com(cenario(), &[4800]); // só 1 medida
        let (r, ..) = rodar(&f, &[12]);
        let r = r.unwrap();
        assert_eq!(r.livre_depois, None);
        assert_eq!(r.fechados, 1);
    }

    #[test]
    fn erro_ao_ler_processos_ou_ram_nao_fecha_nada() {
        let f = Falso::com(cenario(), &[4800, 4800]);
        *f.falhar_listar.lock().unwrap() = true;
        let vistos = visao(&cenario());
        let (db, fase) = (db(), Mutex::new(Fase::Ocioso));
        let ctx = ContextoFechar { proc: &f, db: &db, fase: &fase, protecao: &ctx_prot(), agora: 1 };
        assert!(fechar(&ctx, &vistos, &[12]).is_err());
        *f.falhar_listar.lock().unwrap() = false;
        f.livres.lock().unwrap().clear();
        assert!(fechar(&ctx, &vistos, &[12]).is_err());
        assert!(f.encerrados.lock().unwrap().is_empty());
        assert_eq!(*fase.lock().unwrap(), Fase::Ocioso);
    }

    #[test]
    fn reabrir_so_no_primeiro_fechado_de_cada_programa() {
        let f = Falso::com(cenario(), &[4800, 6000]);
        let (r, ..) = rodar(&f, &[10, 11, 12]);
        let r = r.unwrap();
        let com: Vec<u32> = r.itens.iter().filter(|i| i.reabrir_id.is_some()).map(|i| i.pid).collect();
        assert_eq!(com, vec![10, 12], "um por programa: chrome (10) e Discord (12)");
    }

    #[test]
    fn reabrir_valida_o_item_o_caminho_e_nao_repete() {
        let exe = std::env::temp_dir().join("otimizaai-teste-reabrir-programa.exe");
        std::fs::write(&exe, b"x").unwrap();
        let exe_txt = exe.to_string_lossy().into_owned();
        let f = Falso::default();
        let (db, ctx) = (db(), ctx_prot());
        let (_, ids) = registro::iniciar_fechamento(
            &travar(&db),
            1,
            10,
            &[
                NovoFechado { pid: 1, nome: "meu.exe", exe: Some(&exe_txt), bytes: 1 },
                NovoFechado { pid: 2, nome: "negado.exe", exe: Some(&exe_txt), bytes: 1 },
                NovoFechado { pid: 3, nome: "dwm.exe", exe: Some("C:\\Windows\\dwm.exe"), bytes: 1 },
            ],
        )
        .unwrap();
        registro::marcar_item_fechado(&travar(&db), ids[0], ResultadoProcesso::Fechado, None).unwrap();
        registro::marcar_item_fechado(&travar(&db), ids[1], ResultadoProcesso::AcessoNegado, None).unwrap();
        registro::marcar_item_fechado(&travar(&db), ids[2], ResultadoProcesso::Fechado, None).unwrap();
        assert!(reabrir(&f, &db, &ctx, ids[1]).is_err(), "não fechou: não reabre");
        assert!(reabrir(&f, &db, &ctx, ids[2]).is_err(), "protegido: não reabre");
        assert!(reabrir(&f, &db, &ctx, 9999).is_err());
        assert!(f.abertos.lock().unwrap().is_empty());
        reabrir(&f, &db, &ctx, ids[0]).unwrap();
        assert_eq!(*f.abertos.lock().unwrap(), vec![exe_txt.clone()]);
        assert!(reabrir(&f, &db, &ctx, ids[0]).is_err(), "já reaberto");
        std::fs::remove_file(&exe).unwrap();
        let (_, ids2) = registro::iniciar_fechamento(&travar(&db), 2, 10, &[NovoFechado { pid: 4, nome: "meu.exe", exe: Some(&exe_txt), bytes: 1 }]).unwrap();
        registro::marcar_item_fechado(&travar(&db), ids2[0], ResultadoProcesso::Fechado, None).unwrap();
        assert!(reabrir(&f, &db, &ctx, ids2[0]).unwrap_err().contains("não está mais"));
    }

    #[test]
    fn diagnostico_so_le_e_lista_os_maiores_sem_protegidos() {
        let f = Falso::com(cenario(), &[4800]);
        let d = diagnostico(&f, &ctx_prot()).unwrap();
        assert_eq!(d.total_bytes - d.em_uso_bytes, d.livre_bytes);
        assert_eq!(d.cache_bytes, Some(2400 * MB));
        let nomes: Vec<_> = d.maiores.iter().map(|c| c.nome_exibicao.as_str()).collect();
        assert_eq!(nomes, ["Discord", "chrome"]);
        assert!(f.encerrados.lock().unwrap().is_empty());
    }

    #[test]
    fn bundle_do_mac_vira_o_app() {
        assert_eq!(bundle_do_exe("/Applications/Foo.app/Contents/MacOS/foo").as_deref(), Some("/Applications/Foo.app"));
        assert_eq!(bundle_do_exe("/usr/local/bin/foo"), None);
    }

    #[test]
    fn fase_serializa_para_a_tela() {
        assert_eq!(serde_json::to_string(&Fase::Ocioso).unwrap(), "{\"fase\":\"ocioso\"}");
        assert_eq!(serde_json::to_string(&Fase::Esperando { restantes_s: 2 }).unwrap(), "{\"fase\":\"esperando\",\"restantes_s\":2}");
    }
}
