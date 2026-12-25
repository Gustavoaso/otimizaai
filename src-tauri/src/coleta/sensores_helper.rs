//! Leitura de sensores com administrador (D-090, RN30): inicia e lê o `sensores-helper` (LibreHardwareMonitor).
//! Só Windows. O app nunca é elevado: o auxiliar sobe por PowerShell `Start-Process -Verb RunAs` (UAC, como o
//! Avançado e o Modo mínimo), só depois do clique do dono. Como o UAC não deixa ligar pipes ao processo elevado,
//! a troca é por arquivos na pasta de dados do app: o auxiliar grava a saída (rename atômico, 1 s) e o app lê;
//! para parar, o app cria o arquivo "parar" (nunca TerminateProcess) e o auxiliar também sai sozinho se o app morrer.
//! A coleta de 1 s só lê o último valor guardado aqui, com validade de 10 s (RN11, RN15). Tudo que se testa sem
//! Windows (JSON, validade, transições de estado, script) é puro; só `windows_impl` toca o sistema.
#![cfg_attr(not(windows), allow(dead_code))]

use super::gpu_uso::{AGUARDANDO_LEITURA, LEITURA_VELHA};
use super::sensor::SEM_SENSOR;
use super::wmi_leitor::{VALIDADE, validar};
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime};

/// PREMISSA: o mesmo teto do NVML (150 °C); acima disso, ou zero/negativo, não é temperatura de chip
const TEMPERATURA_MAXIMA_C: f64 = 150.0;
/// A saída tem uns 40 bytes; mais que isto não é a saída do auxiliar
const TAMANHO_MAXIMO_BYTES: u64 = 512;

pub const NOME_AUXILIAR: &str = "sensores-helper.exe";
/// Nomes dos arquivos de troca de UMA execução. Cada ativação tem o seu id: o "parar" de uma execução nunca é
/// apagado nem reaproveitado, então um auxiliar que sobrou vivo (PowerShell fechado à força) ainda vê o próprio
/// "parar" e sai, e uma execução nova nunca é parada nem alimentada por arquivo da antiga
pub fn nomes_da_execucao(id: &str) -> (String, String) {
    (format!("sensores-saida-{id}.json"), format!("sensores-parar-{id}"))
}

/// O que a UI vê. Motivos de erro são códigos curtos que a tela traduz (`src/hooks/sensores.ts`)
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum EstadoSensores {
    Inativo,
    AguardandoUac,
    Ativo,
    /// O dono cancelou o UAC: nada mudou
    Recusado,
    Erro { motivo: String },
}

fn erro(motivo: &str) -> EstadoSensores {
    EstadoSensores::Erro { motivo: motivo.to_string() }
}

/// O que o auxiliar entregou; campo ausente = sem leitura
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DadosSensores {
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
}

fn temperatura_plausivel(valor: &serde_json::Value) -> Result<Option<f32>, ()> {
    match valor {
        serde_json::Value::Null => Ok(None),
        serde_json::Value::Number(n) => {
            let v = n.as_f64().ok_or(())?;
            Ok((v.is_finite() && v > 0.0 && v <= TEMPERATURA_MAXIMA_C).then_some(v as f32))
        }
        _ => Err(()),
    }
}

/// Conteúdo do arquivo → dados. Só números: campo que não é número rejeita o arquivo inteiro; número fora
/// da faixa só descarta aquele campo (nunca vira temperatura). Campos desconhecidos são ignorados
pub fn interpretar_saida(texto: &str) -> Option<DadosSensores> {
    if texto.len() as u64 > TAMANHO_MAXIMO_BYTES {
        return None;
    }
    let json: serde_json::Value = serde_json::from_str(texto.trim()).ok()?;
    let objeto = json.as_object()?;
    let campo = |nome: &str| temperatura_plausivel(objeto.get(nome).unwrap_or(&serde_json::Value::Null));
    Some(DadosSensores { cpu_temp: campo("cpu_temp").ok()?, gpu_temp: campo("gpu_temp").ok()? })
}

/// Lê o arquivo de saída. Arquivo mais velho que a validade (auxiliar travado ou morto sem limpar) não vale
pub fn ler_saida(caminho: &Path, agora: SystemTime) -> Option<DadosSensores> {
    let arquivo = std::fs::File::open(caminho).ok()?;
    let modificado = arquivo.metadata().ok()?.modified().ok()?;
    if agora.duration_since(modificado).is_ok_and(|idade| idade > VALIDADE) {
        return None;
    }
    let mut texto = String::new();
    arquivo.take(TAMANHO_MAXIMO_BYTES + 1).read_to_string(&mut texto).ok()?;
    interpretar_saida(&texto)
}

// ---- Estado compartilhado ----

struct Estado {
    estado: EstadoSensores,
    guardada: Option<(Instant, DadosSensores)>,
    /// Existe a thread que cuida do processo; só uma por vez
    thread_viva: bool,
    parada_pedida: bool,
    parar: Option<PathBuf>,
}

static ESTADO: Mutex<Estado> =
    Mutex::new(Estado { estado: EstadoSensores::Inativo, guardada: None, thread_viva: false, parada_pedida: false, parar: None });

fn estado() -> MutexGuard<'static, Estado> {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn estado_atual() -> EstadoSensores {
    estado().estado.clone()
}

/// Pedido de ativar: só vale com o auxiliar parado. Devolve o estado a mostrar quando recusa
fn comecar(e: &mut Estado, parar: PathBuf) -> Result<(), EstadoSensores> {
    if matches!(e.estado, EstadoSensores::AguardandoUac | EstadoSensores::Ativo) {
        return Err(e.estado.clone());
    }
    // O auxiliar anterior ainda está saindo: pedir de novo em instantes
    if e.thread_viva {
        return Err(erro("encerrando_anterior"));
    }
    e.estado = EstadoSensores::AguardandoUac;
    e.guardada = None;
    e.thread_viva = true;
    e.parada_pedida = false;
    e.parar = Some(parar);
    Ok(())
}

/// Pedido de desativar: volta a Inativo na hora; devolve o arquivo "parar" a criar se há auxiliar vivo
fn pedir_parada(e: &mut Estado) -> Option<PathBuf> {
    e.estado = EstadoSensores::Inativo;
    e.guardada = None;
    if e.thread_viva {
        e.parada_pedida = true;
        e.parar.clone()
    } else {
        None
    }
}

/// Uma volta de leitura: dado novo vale; o primeiro dado válido é o que torna o estado "ativo"
fn registrar_leitura(e: &mut Estado, dados: Option<DadosSensores>, agora: Instant) {
    if e.parada_pedida {
        return;
    }
    if let Some(d) = dados {
        e.guardada = Some((agora, d));
        if e.estado == EstadoSensores::AguardandoUac {
            e.estado = EstadoSensores::Ativo;
        }
    }
}

/// O processo terminou: guarda o estado final, a menos que o dono tenha desativado (aí já é Inativo)
fn finalizar(e: &mut Estado, final_: EstadoSensores) {
    e.thread_viva = false;
    e.guardada = None;
    if !e.parada_pedida {
        e.estado = final_;
    }
}

/// Código de saída do PowerShell (ver `montar_script`) → estado final
pub fn interpretar_codigo(codigo: Option<i32>) -> EstadoSensores {
    match codigo {
        Some(223) => EstadoSensores::Recusado,
        // 10 + código do auxiliar: 0 = saiu normal (sem o dono pedir, é queda); 2 = o driver/biblioteca não abriu
        Some(10) => erro("auxiliar_encerrou"),
        Some(12) => erro("sensores_nao_abriram"),
        Some(1) => erro("nao_iniciou"),
        Some(_) => erro("auxiliar_falhou"),
        None => erro("powershell_encerrado"),
    }
}

// ---- Leitura para a coleta ----

#[derive(Clone, Copy)]
pub enum Campo {
    Cpu,
    Gpu,
}

/// Regra de escolha de fonte, pura. `None` = auxiliar não está ativo, vale a fonte de sempre. Ativo e sem
/// valor: `Err(motivo)` (aguardando, velha ou o auxiliar não entregou aquele sensor)
pub fn resolver_campo(
    ativo: bool,
    guardada: Option<Result<DadosSensores, u64>>,
    campo: Campo,
) -> Option<Result<f32, &'static str>> {
    if !ativo {
        return None;
    }
    Some(match guardada {
        None => Err(AGUARDANDO_LEITURA),
        Some(Err(_)) => Err(LEITURA_VELHA),
        Some(Ok(d)) => match campo {
            Campo::Cpu => d.cpu_temp,
            Campo::Gpu => d.gpu_temp,
        }
        .ok_or(SEM_SENSOR),
    })
}

fn campo_atual(campo: Campo) -> Option<Result<f32, &'static str>> {
    let e = estado();
    resolver_campo(e.estado == EstadoSensores::Ativo, validar(&e.guardada, Instant::now()), campo)
}

/// Temperatura da CPU do auxiliar: fonte primária quando ativo (RN30)
pub fn temperatura_cpu() -> Option<Result<f32, &'static str>> {
    campo_atual(Campo::Cpu)
}

/// Temperatura da GPU do auxiliar: só reserva, NVML/ADLX vêm primeiro (RN14f, RN30)
pub fn temperatura_gpu() -> Option<Result<f32, &'static str>> {
    campo_atual(Campo::Gpu)
}

// ---- Script do PowerShell ----

/// Caminho absoluto do Windows ("C:\..." ou "\\servidor\...") sem aspas nem controle. Reconhece à mão para o
/// teste valer em qualquer sistema
fn caminho_seguro(c: &str) -> bool {
    let b = c.as_bytes();
    let absoluto = (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || c.starts_with("\\\\");
    absoluto && !c.chars().any(|ch| ch.is_control() || ch == '"')
}

/// Dentro de aspas simples do PowerShell só a aspa precisa de escape; ele trata as tipográficas como simples
fn escapar_aspas_simples(texto: &str) -> String {
    texto.chars().flat_map(|c| if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') { vec![c, c] } else { vec![c] }).collect()
}

/// Texto do `-Command`. Sai com 223 se o dono cancelou o UAC (erro 1223), 1 em outra falha ao iniciar e
/// 10 + o código do auxiliar quando ele rodou até o fim. Os caminhos são do app, nunca da tela
// PREMISSA: igual ao Avançado (elevacao.rs): cancelar o UAC lança exceção com NativeErrorCode 1223 e
// `-PassThru -Wait` traz o ExitCode do processo elevado; `-WindowStyle Hidden` esconde o console do auxiliar.
// Conferir numa VM Windows.
pub fn montar_script(exe: &str, saida: &str, parar: &str, pid_app: u32) -> Result<String, String> {
    if ![exe, saida, parar].into_iter().all(caminho_seguro) {
        return Err("Caminho inválido para o auxiliar de sensores.".into());
    }
    let argumentos = escapar_aspas_simples(&format!("\"{saida}\" \"{parar}\" {pid_app}"));
    Ok(format!(
        "try {{ $p = Start-Process -FilePath '{}' -ArgumentList '{argumentos}' -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ErrorAction Stop; exit (10 + $p.ExitCode) }} catch {{ $e = $_.Exception; while ($e.InnerException) {{ $e = $e.InnerException }}; if ($e.NativeErrorCode -eq 1223) {{ exit 223 }} else {{ exit 1 }} }}",
        escapar_aspas_simples(exe)
    ))
}

/// Remove o prefixo `\\?\` que `canonicalize` põe no Windows (o PowerShell e a lista de caminhos seguros usam a forma comum)
fn sem_prefixo_verbatim(caminho: PathBuf) -> PathBuf {
    let texto = caminho.to_string_lossy();
    match texto.strip_prefix("\\\\?\\") {
        Some(resto) if resto.as_bytes().get(1) == Some(&b':') => PathBuf::from(resto),
        _ => caminho,
    }
}

/// Onde o Tauri coloca o recurso: `sensores-helper/` na pasta de recursos (ou `recursos/sensores-helper/`).
/// O arquivo só vale se, canonicalizado (links resolvidos), continuar dentro da pasta de recursos: processo
/// elevado nunca sai de lá. PREMISSA: com a instalação perMachine (Program Files) só administrador grava
/// nessa pasta (D-035, D-090); sem isso a checagem não protegeria nada. Conferir em VM Windows.
pub fn localizar_auxiliar(pasta_de_recursos: &Path) -> Option<PathBuf> {
    let raiz = pasta_de_recursos.canonicalize().ok()?;
    [
        pasta_de_recursos.join("sensores-helper").join(NOME_AUXILIAR),
        pasta_de_recursos.join("recursos").join("sensores-helper").join(NOME_AUXILIAR),
    ]
    .into_iter()
    .filter_map(|c| c.canonicalize().ok())
    .find(|c| c.is_file() && c.starts_with(&raiz))
    .map(sem_prefixo_verbatim)
}

/// Só vale rodar elevado de pasta que fica dentro de uma das bases protegidas (Program Files). Compara por
/// componentes de caminho (sem diferenciar maiúsculas, como o Windows) para `C:\\Program Files X` não passar.
pub fn dentro_de_pasta_protegida(pasta: &Path, bases: &[PathBuf]) -> bool {
    let minusculo = |p: &Path| -> Vec<String> {
        p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
    };
    let alvo = minusculo(pasta);
    bases.iter().filter(|b| b.components().count() > 1).any(|b| {
        let base = minusculo(b);
        alvo.len() > base.len() && alvo[..base.len()] == base[..]
    })
}

// ---- Commands (a UI só liga e desliga; o caminho do auxiliar nunca vem dela) ----

#[tauri::command]
pub fn get_estado_sensores() -> EstadoSensores {
    estado_atual()
}

#[tauri::command]
pub fn ativar_sensores(app: tauri::AppHandle) -> EstadoSensores {
    #[cfg(windows)]
    {
        windows_impl::ativar(&app)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        erro("so_windows")
    }
}

#[tauri::command]
pub fn desativar_sensores() -> EstadoSensores {
    let parar = pedir_parada(&mut estado());
    if let Some(arquivo) = parar {
        let _ = std::fs::write(arquivo, b"parar");
    }
    EstadoSensores::Inativo
}

/// Chamado ao fechar o app. O auxiliar também sai sozinho se o app morrer (PID)
pub fn parar_ao_fechar() {
    desativar_sensores();
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::time::Duration;
    use tauri::Manager;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const PASSO: Duration = Duration::from_millis(500);
    /// PREMISSA: 5 s bastam para o auxiliar ver o arquivo "parar" (ele confere a cada 1 s); passou, fecha só o PowerShell
    const PRAZO_PARADA: Duration = Duration::from_secs(5);

    pub fn ativar(app: &tauri::AppHandle) -> EstadoSensores {
        let (Ok(recursos), Ok(dados)) = (app.path().resource_dir(), app.path().app_data_dir()) else {
            return erro("pasta_do_app");
        };
        let Some(exe) = localizar_auxiliar(&recursos) else {
            return erro("auxiliar_ausente");
        };
        let bases: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432"].iter().filter_map(|v| std::env::var_os(v)).map(|v| sem_prefixo_verbatim(PathBuf::from(v))).collect();
        if !dentro_de_pasta_protegida(&exe, &bases) {
            return erro("fora_do_program_files");
        }
        let pasta = dados.join("sensores");
        if std::fs::create_dir_all(&pasta).is_err() {
            return erro("pasta_de_dados");
        }
        // Arquivos próprios desta execução: nada de apagar o "parar" de uma execução anterior que pode ainda estar viva
        let id = format!("{}-{}", std::process::id(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis()));
        let (nome_saida, nome_parar) = nomes_da_execucao(&id);
        let (saida, parar) = (pasta.join(nome_saida), pasta.join(nome_parar));
        {
            let mut e = estado();
            if let Err(atual) = comecar(&mut e, parar.clone()) {
                return atual;
            }
        }
        let script = match montar_script(&exe.to_string_lossy(), &saida.to_string_lossy(), &parar.to_string_lossy(), std::process::id()) {
            Ok(s) => s,
            Err(_) => {
                finalizar(&mut estado(), erro("caminho_invalido"));
                return estado_atual();
            }
        };
        std::thread::spawn(move || vigiar(&script, &saida));
        EstadoSensores::AguardandoUac
    }

    /// Roda o PowerShell (que abre o UAC e espera o auxiliar) e lê a saída enquanto ele vive
    fn vigiar(script: &str, saida: &Path) {
        // PREMISSA: o PowerShell do Windows fica em %SystemRoot%\System32\WindowsPowerShell\v1.0 (caminho completo, sem PATH)
        let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let powershell = format!("{raiz}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        let filho = std::process::Command::new(powershell)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        let mut filho = match filho {
            Ok(f) => f,
            Err(_) => {
                finalizar(&mut estado(), erro("powershell"));
                return;
            }
        };
        let mut parada_em: Option<Instant> = None;
        // Depois de fechar o PowerShell à força o auxiliar pode seguir vivo: o arquivo de saída fica (ele
        // mesmo apaga ao ver o "parar", que nunca é removido)
        let mut fechou_a_forca = false;
        let final_ = loop {
            match filho.try_wait() {
                Ok(Some(status)) => break interpretar_codigo(status.code()),
                Ok(None) => {}
                Err(_) => break erro("powershell_encerrado"),
            }
            let pedida = estado().parada_pedida;
            if pedida && parada_em.is_none() {
                parada_em = Some(Instant::now());
            }
            if parada_em.is_some_and(|t| t.elapsed() > PRAZO_PARADA) {
                let _ = filho.kill();
                fechou_a_forca = true;
            }
            let dados = ler_saida(saida, SystemTime::now());
            registrar_leitura(&mut estado(), dados, Instant::now());
            std::thread::sleep(PASSO);
        };
        if !fechou_a_forca {
            let _ = std::fs::remove_file(saida);
        }
        finalizar(&mut estado(), final_);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn novo() -> Estado {
        Estado { estado: EstadoSensores::Inativo, guardada: None, thread_viva: false, parada_pedida: false, parar: None }
    }

    fn dados(cpu: Option<f32>, gpu: Option<f32>) -> DadosSensores {
        DadosSensores { cpu_temp: cpu, gpu_temp: gpu }
    }

    // ---- JSON ----

    #[test]
    fn saida_normal_traz_os_dois_campos() {
        assert_eq!(interpretar_saida("{\"cpu_temp\":55.0,\"gpu_temp\":48.5}\n"), Some(dados(Some(55.0), Some(48.5))));
    }

    #[test]
    fn campo_ausente_ou_nulo_e_sem_leitura_e_objeto_vazio_vale() {
        assert_eq!(interpretar_saida("{\"cpu_temp\":61.0}"), Some(dados(Some(61.0), None)));
        assert_eq!(interpretar_saida("{\"cpu_temp\":null,\"gpu_temp\":40}"), Some(dados(None, Some(40.0))));
        assert_eq!(interpretar_saida("{}"), Some(dados(None, None)));
    }

    #[test]
    fn numero_fora_da_faixa_descarta_so_o_campo() {
        assert_eq!(interpretar_saida("{\"cpu_temp\":0,\"gpu_temp\":150}"), Some(dados(None, Some(150.0))));
        assert_eq!(interpretar_saida("{\"cpu_temp\":-5,\"gpu_temp\":151}"), Some(dados(None, None)));
        assert_eq!(interpretar_saida("{\"cpu_temp\":1e30}"), Some(dados(None, None)));
    }

    #[test]
    fn nao_numero_ou_lixo_rejeita_o_arquivo_inteiro() {
        for texto in [
            "{\"cpu_temp\":\"55\"}",
            "{\"cpu_temp\":55,\"gpu_temp\":true}",
            "{\"cpu_temp\":[55]}",
            "{\"cpu_temp\":{\"a\":1}}",
            "[55]",
            "55",
            "null",
            "",
            "{\"cpu_temp\":55",
            "não é json",
        ] {
            assert_eq!(interpretar_saida(texto), None, "{texto}");
        }
    }

    #[test]
    fn campo_desconhecido_e_ignorado_e_arquivo_grande_demais_nao_vale() {
        assert_eq!(interpretar_saida("{\"cpu_temp\":50,\"ventoinha\":\"x\"}"), Some(dados(Some(50.0), None)));
        let grande = format!("{{\"cpu_temp\":50,\"x\":\"{}\"}}", "a".repeat(600));
        assert_eq!(interpretar_saida(&grande), None);
    }

    // ---- Arquivo ----

    fn arquivo_de_teste(nome: &str, conteudo: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("otimizaai-sensores-teste-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join(nome);
        std::fs::write(&caminho, conteudo).unwrap();
        caminho
    }

    #[test]
    fn le_arquivo_recente_e_recusa_o_velho_o_inexistente_e_o_invalido() {
        let bom = arquivo_de_teste("bom.json", "{\"cpu_temp\":57.5}");
        let agora = SystemTime::now();
        assert_eq!(ler_saida(&bom, agora), Some(dados(Some(57.5), None)));
        // até a validade de 10 s vale (como as outras fontes); passou, não
        assert_eq!(ler_saida(&bom, agora + VALIDADE - Duration::from_secs(2)), Some(dados(Some(57.5), None)));
        assert_eq!(ler_saida(&bom, agora + VALIDADE + Duration::from_secs(2)), None);
        assert_eq!(ler_saida(&bom.with_file_name("nao-existe.json"), agora), None);
        let lixo = arquivo_de_teste("lixo.json", "{\"cpu_temp\":\"quente\"}");
        assert_eq!(ler_saida(&lixo, agora), None);
    }

    // ---- Escolha de fonte ----

    #[test]
    fn inativo_nao_mexe_na_fonte_de_sempre() {
        assert_eq!(resolver_campo(false, Some(Ok(dados(Some(50.0), None))), Campo::Cpu), None);
    }

    #[test]
    fn ativo_usa_o_campo_certo_e_explica_a_ausencia() {
        let d = dados(Some(70.0), None);
        assert_eq!(resolver_campo(true, Some(Ok(d)), Campo::Cpu), Some(Ok(70.0)));
        assert_eq!(resolver_campo(true, Some(Ok(d)), Campo::Gpu), Some(Err(SEM_SENSOR)));
        assert_eq!(resolver_campo(true, None, Campo::Cpu), Some(Err(AGUARDANDO_LEITURA)));
        assert_eq!(resolver_campo(true, Some(Err(12)), Campo::Cpu), Some(Err(LEITURA_VELHA)));
    }

    #[test]
    fn validade_de_10_s_vem_do_guardado() {
        let t0 = Instant::now();
        let guardada = Some((t0, dados(Some(60.0), None)));
        assert_eq!(validar(&guardada, t0 + Duration::from_secs(10)), Some(Ok(dados(Some(60.0), None))));
        assert_eq!(validar(&guardada, t0 + Duration::from_secs(11)), Some(Err(11)));
    }

    // ---- Estados ----

    #[test]
    fn ativar_vai_para_aguardando_e_o_primeiro_dado_valido_torna_ativo() {
        let mut e = novo();
        assert_eq!(comecar(&mut e, PathBuf::from("p")), Ok(()));
        assert_eq!(e.estado, EstadoSensores::AguardandoUac);
        registrar_leitura(&mut e, None, Instant::now());
        assert_eq!(e.estado, EstadoSensores::AguardandoUac);
        registrar_leitura(&mut e, Some(dados(Some(50.0), None)), Instant::now());
        assert_eq!(e.estado, EstadoSensores::Ativo);
        assert!(e.guardada.is_some());
    }

    #[test]
    fn nao_inicia_duas_vezes_nem_com_o_anterior_ainda_saindo() {
        let mut e = novo();
        comecar(&mut e, PathBuf::from("p")).unwrap();
        assert_eq!(comecar(&mut e, PathBuf::from("p")), Err(EstadoSensores::AguardandoUac));
        pedir_parada(&mut e);
        assert_eq!(e.estado, EstadoSensores::Inativo);
        assert_eq!(comecar(&mut e, PathBuf::from("p")), Err(erro("encerrando_anterior")));
        finalizar(&mut e, erro("auxiliar_encerrou"));
        assert_eq!(e.estado, EstadoSensores::Inativo, "o dono desativou: o fim do processo não vira erro");
        assert_eq!(comecar(&mut e, PathBuf::from("p")), Ok(()));
    }

    #[test]
    fn desativar_com_auxiliar_vivo_manda_criar_o_arquivo_parar_e_ignora_leituras_tardias() {
        let mut e = novo();
        comecar(&mut e, PathBuf::from("pasta/parar")).unwrap();
        registrar_leitura(&mut e, Some(dados(Some(50.0), None)), Instant::now());
        assert_eq!(pedir_parada(&mut e), Some(PathBuf::from("pasta/parar")));
        registrar_leitura(&mut e, Some(dados(Some(51.0), None)), Instant::now());
        assert_eq!((e.estado.clone(), e.guardada.is_some()), (EstadoSensores::Inativo, false));
    }

    #[test]
    fn desativar_sem_auxiliar_nao_cria_arquivo_e_limpa_o_erro() {
        let mut e = novo();
        e.estado = EstadoSensores::Recusado;
        assert_eq!(pedir_parada(&mut e), None);
        assert_eq!(e.estado, EstadoSensores::Inativo);
    }

    #[test]
    fn processo_que_cai_sozinho_vira_erro_e_para_de_valer_a_leitura() {
        let mut e = novo();
        comecar(&mut e, PathBuf::from("p")).unwrap();
        registrar_leitura(&mut e, Some(dados(Some(50.0), None)), Instant::now());
        finalizar(&mut e, interpretar_codigo(Some(10)));
        assert_eq!(e.estado, erro("auxiliar_encerrou"));
        assert!(e.guardada.is_none() && !e.thread_viva);
    }

    #[test]
    fn codigos_do_powershell() {
        assert_eq!(interpretar_codigo(Some(223)), EstadoSensores::Recusado);
        assert_eq!(interpretar_codigo(Some(12)), erro("sensores_nao_abriram"));
        assert_eq!(interpretar_codigo(Some(1)), erro("nao_iniciou"));
        assert_eq!(interpretar_codigo(Some(74)), erro("auxiliar_falhou"));
        assert_eq!(interpretar_codigo(None), erro("powershell_encerrado"));
    }

    #[test]
    fn estado_vai_para_a_tela_com_o_nome_do_estado() {
        let json = |e: &EstadoSensores| serde_json::to_string(e).unwrap();
        assert_eq!(json(&EstadoSensores::AguardandoUac), "{\"estado\":\"aguardando_uac\"}");
        assert_eq!(json(&erro("auxiliar_ausente")), "{\"estado\":\"erro\",\"motivo\":\"auxiliar_ausente\"}");
    }

    // ---- Script ----

    #[test]
    fn script_pede_uac_com_os_tres_argumentos_e_trata_o_cancelamento() {
        let s = montar_script("C:\\App\\sensores-helper.exe", "C:\\Dados\\saida.json", "C:\\Dados\\parar", 4321).unwrap();
        assert!(s.contains("-FilePath 'C:\\App\\sensores-helper.exe'"));
        assert!(s.contains("-ArgumentList '\"C:\\Dados\\saida.json\" \"C:\\Dados\\parar\" 4321'"));
        assert!(s.contains("-Verb RunAs") && s.contains("exit 223") && s.contains("1223"));
    }

    #[test]
    fn script_dobra_aspa_simples_do_caminho_e_recusa_caminho_estranho() {
        let s = montar_script("C:\\O'Brien\\h.exe", "C:\\D\\s", "C:\\D\\p", 1).unwrap();
        assert!(s.contains("'C:\\O''Brien\\h.exe'"));
        for ruim in ["", "relativo\\h.exe", "C:\\a\"b", "C:\\a\nb"] {
            assert!(montar_script(ruim, "C:\\D\\s", "C:\\D\\p", 1).is_err(), "{ruim:?}");
            assert!(montar_script("C:\\h.exe", ruim, "C:\\D\\p", 1).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn localiza_o_auxiliar_so_se_o_arquivo_existe() {
        let raiz = std::env::temp_dir().join(format!("otimizaai-aux-teste-{}", std::process::id()));
        assert_eq!(localizar_auxiliar(&raiz), None);
        std::fs::create_dir_all(raiz.join("sensores-helper")).unwrap();
        std::fs::write(raiz.join("sensores-helper").join(NOME_AUXILIAR), b"x").unwrap();
        let esperado = raiz.join("sensores-helper").join(NOME_AUXILIAR).canonicalize().unwrap();
        assert_eq!(localizar_auxiliar(&raiz), Some(esperado));
    }

    // Link dentro da pasta de recursos que aponta para fora dela: processo elevado nunca roda de lá
    #[cfg(unix)]
    #[test]
    fn recusa_o_auxiliar_que_resolve_para_fora_da_pasta_de_recursos() {
        let base = std::env::temp_dir().join(format!("otimizaai-aux-fora-{}", std::process::id()));
        let raiz = base.join("recursos-do-app");
        let fora = base.join("fora");
        std::fs::create_dir_all(raiz.join("sensores-helper")).unwrap();
        std::fs::create_dir_all(&fora).unwrap();
        std::fs::write(fora.join(NOME_AUXILIAR), b"x").unwrap();
        let _ = std::fs::remove_file(raiz.join("sensores-helper").join(NOME_AUXILIAR));
        std::os::unix::fs::symlink(fora.join(NOME_AUXILIAR), raiz.join("sensores-helper").join(NOME_AUXILIAR)).unwrap();
        assert_eq!(localizar_auxiliar(&raiz), None);
    }

    #[test]
    fn so_aceita_auxiliar_dentro_de_program_files() {
        // Barra comum: vale nos dois sistemas
        let bases_u = vec![PathBuf::from("/Program Files")];
        let u = |c: &str| dentro_de_pasta_protegida(&PathBuf::from(c), &bases_u);
        assert!(u("/program files/OtimizaAi/sensores-helper/x.exe"));
        assert!(!u("/Program Files X/OtimizaAi/x.exe"));
        assert!(!u("/Users/ana/AppData/Local/OtimizaAi/x.exe"));
        assert!(!u("/Program Files"));
        assert!(u("/Program Files/a"));
        assert!(!dentro_de_pasta_protegida(Path::new("/x"), &[PathBuf::from("/")]));
    }

    #[test]
    fn tira_o_prefixo_verbatim_so_de_caminho_com_unidade() {
        assert_eq!(sem_prefixo_verbatim(PathBuf::from("\\\\?\\C:\\App\\x.exe")), PathBuf::from("C:\\App\\x.exe"));
        assert_eq!(sem_prefixo_verbatim(PathBuf::from("\\\\?\\UNC\\srv\\x")), PathBuf::from("\\\\?\\UNC\\srv\\x"));
        assert_eq!(sem_prefixo_verbatim(PathBuf::from("C:\\App")), PathBuf::from("C:\\App"));
    }

    #[test]
    fn cada_execucao_tem_arquivos_proprios() {
        let (saida_a, parar_a) = nomes_da_execucao("10-1");
        let (saida_b, parar_b) = nomes_da_execucao("10-2");
        assert_ne!(parar_a, parar_b);
        assert_ne!(saida_a, saida_b);
        assert_eq!((saida_a.as_str(), parar_a.as_str()), ("sensores-saida-10-1.json", "sensores-parar-10-1"));
    }

    // Dentro de aspas simples do PowerShell, $, crase e ; são texto: o caminho segue inteiro e a aspa simples é dobrada
    #[test]
    fn caracteres_de_shell_no_caminho_ficam_literais() {
        for c in ["C:\\Users\\a$b\\h.exe", "C:\\Users\\a`b\\h.exe", "C:\\Users\\a;b\\h.exe", "C:\\Users\\$(calc)\\h.exe"] {
            assert!(caminho_seguro(c), "{c}");
            let s = montar_script(c, "C:\\D\\s", "C:\\D\\p", 1).unwrap();
            assert!(s.contains(&format!("-FilePath '{c}' ")), "{c}");
        }
        let s = montar_script("C:\\x'; calc; '\\h.exe", "C:\\D\\s", "C:\\D\\p", 1).unwrap();
        assert!(s.contains("-FilePath 'C:\\x''; calc; ''\\h.exe' "));
        let s = montar_script("C:\\h.exe", "C:\\D\\a$b;`c", "C:\\D\\p", 1).unwrap();
        assert!(s.contains("-ArgumentList '\"C:\\D\\a$b;`c\" \"C:\\D\\p\" 1'"));
    }
}
