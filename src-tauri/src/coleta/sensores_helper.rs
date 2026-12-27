//! Leitura de sensores com administrador (D-090, D-092, RN30): dispara e lê o `sensores-helper` (LibreHardwareMonitor).
//! Só Windows. O app nunca é elevado: o instalador registra a tarefa agendada `OtimizaAi-Sensores` (privilégio alto,
//! só sob demanda, sem argumentos) e o app a dispara ao abrir com `schtasks /run`, sem UAC. O auxiliar grava a saída
//! em `%ProgramData%\OtimizaAi\sensores\sensores.json` (pasta protegida, rename atômico, 1 s) e o app só LÊ; o
//! auxiliar encerra sozinho quando o app deixa de existir. A coleta de 1 s só lê o último valor guardado aqui, com
//! validade de 10 s (RN11, RN15). Tudo que se testa sem Windows (JSON, validade, estados, comando) é puro; só
//! `windows_impl` toca o sistema.
#![cfg_attr(not(windows), allow(dead_code))]

use super::gpu_uso::{AGUARDANDO_LEITURA, LEITURA_VELHA};
use super::sensor::SEM_SENSOR;
use super::wmi_leitor::{VALIDADE, validar};
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

/// PREMISSA: o mesmo teto do NVML (150 °C); acima disso, ou zero/negativo, não é temperatura de chip
const TEMPERATURA_MAXIMA_C: f64 = 150.0;
/// A saída tem uns 40 bytes; mais que isto não é a saída do auxiliar
const TAMANHO_MAXIMO_BYTES: u64 = 512;
/// PREMISSA: 10 s bastam para a tarefa subir o auxiliar e ele gravar a primeira saída (RN30)
const PRAZO_SUBIDA: Duration = Duration::from_secs(10);
/// Intervalo mínimo entre dois disparos da tarefa (RN30)
const INTERVALO_NOVA_TENTATIVA: Duration = Duration::from_secs(30);

pub const NOME_AUXILIAR: &str = "sensores-helper.exe";
/// Nome da tarefa agendada criada pelo instalador (`instalador-hooks.nsh`); os dois lados precisam ser iguais
pub const NOME_TAREFA: &str = "OtimizaAi-Sensores";

/// O que a UI vê. Motivos de erro são códigos curtos que a tela traduz (`src/hooks/sensores.ts`)
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "estado", rename_all = "snake_case")]
pub enum EstadoSensores {
    /// Ainda não tentou (ou não é Windows)
    Inativo,
    /// Tarefa disparada, esperando a primeira saída do auxiliar
    Iniciando,
    Ativo,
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

/// Lê o arquivo de saída. Link não vale (a pasta é protegida, mas o app confere mesmo assim) e arquivo mais
/// velho que a validade (auxiliar travado ou morto sem limpar) também não
pub fn ler_saida(caminho: &Path, agora: SystemTime) -> Option<DadosSensores> {
    if std::fs::symlink_metadata(caminho).ok()?.file_type().is_symlink() {
        return None;
    }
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
    /// Quando a tarefa foi disparada (ou falhou ao disparar) pela última vez
    disparada_em: Option<Instant>,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado { estado: EstadoSensores::Inativo, guardada: None, disparada_em: None });

fn estado() -> MutexGuard<'static, Estado> {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn estado_atual() -> EstadoSensores {
    estado().estado.clone()
}

/// O que a thread de vigia deve fazer a seguir
#[derive(Debug, Clone, Copy, PartialEq)]
enum Acao {
    Nada,
    Disparar,
    /// Erro que repetir não resolve (tarefa ausente, app fora do Program Files): a thread acaba
    Encerrar,
}

/// Motivos em que vale tentar de novo (≥ 30 s): o auxiliar não subiu a tempo ou parou
fn pode_tentar_de_novo(motivo: &str) -> bool {
    matches!(motivo, "auxiliar_nao_subiu" | "auxiliar_parou")
}

/// Uma volta da vigia. Dado novo e válido sempre vale e liga o estado; sem dado, decide pelo estado e pelo tempo
fn avancar(e: &mut Estado, dados: Option<DadosSensores>, agora: Instant) -> Acao {
    if let Some(d) = dados {
        e.guardada = Some((agora, d));
        e.estado = EstadoSensores::Ativo;
        return Acao::Nada;
    }
    let desde_o_disparo = e.disparada_em.map(|t| agora.saturating_duration_since(t));
    match e.estado.clone() {
        EstadoSensores::Inativo => if desde_o_disparo.is_none() { Acao::Disparar } else { Acao::Nada },
        EstadoSensores::Iniciando => {
            if desde_o_disparo.is_some_and(|d| d > PRAZO_SUBIDA) {
                e.estado = erro("auxiliar_nao_subiu");
            }
            Acao::Nada
        }
        EstadoSensores::Ativo => {
            // Saída velha: o auxiliar parou com o app aberto. A espera de 30 s para nova tentativa conta daqui
            if matches!(validar(&e.guardada, agora), Some(Err(_))) {
                e.estado = erro("auxiliar_parou");
                e.guardada = None;
                e.disparada_em = Some(agora);
            }
            Acao::Nada
        }
        EstadoSensores::Erro { motivo } => {
            if !pode_tentar_de_novo(&motivo) {
                Acao::Encerrar
            } else if desde_o_disparo.is_some_and(|d| d >= INTERVALO_NOVA_TENTATIVA) {
                Acao::Disparar
            } else {
                Acao::Nada
            }
        }
    }
}

/// Resultado do `schtasks /run`: ok = esperar a saída; erro = motivo para a tela
fn registrar_disparo(e: &mut Estado, resultado: Result<(), &str>, agora: Instant) {
    e.disparada_em = Some(agora);
    e.guardada = None;
    e.estado = match resultado {
        Ok(()) => EstadoSensores::Iniciando,
        Err(motivo) => erro(motivo),
    };
}

fn registrar_erro_inicial(motivo: &str) {
    let mut e = estado();
    e.estado = erro(motivo);
}

/// Código de saída do `schtasks /run`: 0 = tarefa pedida. PREMISSA: qualquer outro código (tarefa inexistente,
/// sem permissão, conta padrão) vira o mesmo motivo; o texto localizado do `schtasks` não é lido. Conferir numa VM Windows.
pub fn interpretar_codigo_tarefa(codigo: Option<i32>) -> Result<(), &'static str> {
    match codigo {
        Some(0) => Ok(()),
        _ => Err("tarefa_nao_iniciou"),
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

// ---- Caminhos e comando (puros) ----

/// Caminho absoluto do Windows ("C:\..." ou "\\servidor\...") sem aspas nem controle. Reconhece à mão para o
/// teste valer em qualquer sistema
fn caminho_seguro(c: &str) -> bool {
    let b = c.as_bytes();
    let absoluto = (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || c.starts_with("\\\\");
    absoluto && !c.chars().any(|ch| ch.is_control() || ch == '"')
}

/// Comando que dispara a tarefa: `schtasks.exe` por caminho completo (sem PATH) e argumentos fixos. Nada vem da
/// tela; só a raiz do Windows entra no caminho
pub fn montar_comando_tarefa(raiz_do_windows: &str) -> Result<(String, [&'static str; 3]), String> {
    if !caminho_seguro(raiz_do_windows) {
        return Err("Raiz do Windows inválida.".into());
    }
    let raiz = raiz_do_windows.trim_end_matches('\\');
    Ok((format!("{raiz}\\System32\\schtasks.exe"), ["/run", "/tn", NOME_TAREFA]))
}

/// Arquivo de saída na pasta de troca protegida. PREMISSA: `%ProgramData%` (C:\ProgramData) só é gravável
/// por administrador na subpasta que o auxiliar cria com ACL própria (RN30); o app só lê
pub fn caminho_da_saida(program_data: &str) -> Result<PathBuf, String> {
    if !caminho_seguro(program_data) {
        return Err("Pasta ProgramData inválida.".into());
    }
    Ok(PathBuf::from(format!("{}\\OtimizaAi\\sensores\\sensores.json", program_data.trim_end_matches('\\'))))
}

/// Remove o prefixo `\\?\` que `canonicalize` põe no Windows (a lista de caminhos seguros usa a forma comum)
fn sem_prefixo_verbatim(caminho: PathBuf) -> PathBuf {
    let texto = caminho.to_string_lossy();
    match texto.strip_prefix("\\\\?\\") {
        Some(resto) if resto.as_bytes().get(1) == Some(&b':') => PathBuf::from(resto),
        _ => caminho,
    }
}

/// Onde o Tauri coloca o recurso: `sensores-helper/` na pasta de recursos (ou `recursos/sensores-helper/`).
/// O arquivo só vale se, canonicalizado (links resolvidos), continuar dentro da pasta de recursos.
/// PREMISSA: com a instalação perMachine (Program Files) só administrador grava nessa pasta (D-035, D-090);
/// sem isso a checagem não protegeria nada. Conferir em VM Windows.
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

/// Só vale confiar no auxiliar que fica dentro de uma das bases protegidas (Program Files). Compara por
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

// ---- Commands e partida (a UI só lê o estado; nada vem dela) ----

#[tauri::command]
pub fn get_estado_sensores() -> EstadoSensores {
    estado_atual()
}

/// Chamado uma vez ao abrir o app: dispara a tarefa e fica vigiando a saída. Fora do Windows não faz nada
pub fn iniciar(app: &tauri::AppHandle) {
    #[cfg(windows)]
    windows_impl::iniciar(app);
    #[cfg(not(windows))]
    let _ = app;
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use tauri::Manager;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const PASSO: Duration = Duration::from_millis(500);

    pub fn iniciar(app: &tauri::AppHandle) {
        let recursos = app.path().resource_dir().ok();
        std::thread::spawn(move || vigiar(recursos));
    }

    /// Confere onde o app está e onde fica a saída; erro aqui não tem conserto em tempo de execução
    fn preparar(recursos: Option<PathBuf>) -> Result<PathBuf, &'static str> {
        let recursos = recursos.ok_or("pasta_do_app")?;
        let exe = localizar_auxiliar(&recursos).ok_or("auxiliar_ausente")?;
        let bases: Vec<PathBuf> = ["ProgramFiles", "ProgramW6432"]
            .iter()
            .filter_map(|v| std::env::var_os(v))
            .map(|v| sem_prefixo_verbatim(PathBuf::from(v)))
            .collect();
        if !dentro_de_pasta_protegida(&exe, &bases) {
            return Err("fora_do_program_files");
        }
        let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
        caminho_da_saida(&program_data).map_err(|_| "caminho_invalido")
    }

    /// `schtasks /run /tn OtimizaAi-Sensores`: sem janela, sem UAC (a tarefa já tem o privilégio alto)
    // PREMISSA: o usuário que instalou consegue rodar a própria tarefa sem elevação; conta padrão não consegue
    // (RN30). Conferir numa VM Windows.
    fn disparar_tarefa() -> Result<(), &'static str> {
        let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let (exe, args) = montar_comando_tarefa(&raiz).map_err(|_| "caminho_invalido")?;
        let codigo = std::process::Command::new(exe)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .ok()
            .and_then(|s| s.code());
        interpretar_codigo_tarefa(codigo)
    }

    fn vigiar(recursos: Option<PathBuf>) {
        let saida = match preparar(recursos) {
            Ok(s) => s,
            Err(motivo) => return registrar_erro_inicial(motivo),
        };
        loop {
            let dados = ler_saida(&saida, SystemTime::now());
            let acao = avancar(&mut estado(), dados, Instant::now());
            match acao {
                Acao::Nada => {}
                Acao::Encerrar => return,
                Acao::Disparar => {
                    let resultado = disparar_tarefa();
                    registrar_disparo(&mut estado(), resultado, Instant::now());
                }
            }
            std::thread::sleep(PASSO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn novo() -> Estado {
        Estado { estado: EstadoSensores::Inativo, guardada: None, disparada_em: None }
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

    #[cfg(unix)]
    #[test]
    fn saida_que_e_link_nao_vale() {
        let real = arquivo_de_teste("real.json", "{\"cpu_temp\":57.5}");
        let link = real.with_file_name("link.json");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(ler_saida(&link, SystemTime::now()), None);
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

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn primeira_volta_dispara_a_tarefa_uma_vez_so() {
        let mut e = novo();
        let t = t0();
        assert_eq!(avancar(&mut e, None, t), Acao::Disparar);
        registrar_disparo(&mut e, Ok(()), t);
        assert_eq!(e.estado, EstadoSensores::Iniciando);
        assert_eq!(avancar(&mut e, None, t + Duration::from_secs(5)), Acao::Nada);
        assert_eq!(e.estado, EstadoSensores::Iniciando);
    }

    #[test]
    fn primeiro_dado_valido_liga_e_guarda() {
        let mut e = novo();
        registrar_disparo(&mut e, Ok(()), t0());
        let t = t0() + Duration::from_secs(2);
        assert_eq!(avancar(&mut e, Some(dados(Some(50.0), None)), t), Acao::Nada);
        assert_eq!(e.estado, EstadoSensores::Ativo);
        assert_eq!(e.guardada, Some((t, dados(Some(50.0), None))));
    }

    #[test]
    fn auxiliar_que_nao_sobe_em_10_s_vira_erro_e_so_tenta_de_novo_apos_30_s() {
        let mut e = novo();
        let t = t0();
        registrar_disparo(&mut e, Ok(()), t);
        assert_eq!(avancar(&mut e, None, t + Duration::from_secs(10)), Acao::Nada);
        assert_eq!(e.estado, EstadoSensores::Iniciando);
        assert_eq!(avancar(&mut e, None, t + Duration::from_secs(11)), Acao::Nada);
        assert_eq!(e.estado, erro("auxiliar_nao_subiu"));
        assert_eq!(avancar(&mut e, None, t + Duration::from_secs(29)), Acao::Nada);
        assert_eq!(avancar(&mut e, None, t + Duration::from_secs(30)), Acao::Disparar);
    }

    #[test]
    fn dado_que_chega_depois_do_prazo_ainda_liga() {
        let mut e = novo();
        let t = t0();
        registrar_disparo(&mut e, Ok(()), t);
        avancar(&mut e, None, t + Duration::from_secs(11));
        avancar(&mut e, Some(dados(Some(60.0), None)), t + Duration::from_secs(12));
        assert_eq!(e.estado, EstadoSensores::Ativo);
    }

    #[test]
    fn auxiliar_que_para_com_o_app_aberto_vira_erro_e_espera_30_s() {
        let mut e = novo();
        let t = t0();
        registrar_disparo(&mut e, Ok(()), t);
        avancar(&mut e, Some(dados(Some(50.0), None)), t + Duration::from_secs(1));
        // sem dado novo por mais de 10 s desde o último guardado
        let t1 = t + Duration::from_secs(20);
        assert_eq!(avancar(&mut e, None, t1), Acao::Nada);
        assert_eq!(e.estado, erro("auxiliar_parou"));
        assert!(e.guardada.is_none());
        assert_eq!(avancar(&mut e, None, t1 + Duration::from_secs(29)), Acao::Nada);
        assert_eq!(avancar(&mut e, None, t1 + Duration::from_secs(30)), Acao::Disparar);
    }

    #[test]
    fn falha_ao_disparar_a_tarefa_e_erro_sem_nova_tentativa() {
        let mut e = novo();
        let t = t0();
        registrar_disparo(&mut e, interpretar_codigo_tarefa(Some(1)), t);
        assert_eq!(e.estado, erro("tarefa_nao_iniciou"));
        assert_eq!(avancar(&mut e, None, t + Duration::from_secs(120)), Acao::Encerrar);
    }

    #[test]
    fn codigos_do_schtasks() {
        assert_eq!(interpretar_codigo_tarefa(Some(0)), Ok(()));
        for c in [Some(1), Some(-1), Some(5), None] {
            assert_eq!(interpretar_codigo_tarefa(c), Err("tarefa_nao_iniciou"), "{c:?}");
        }
    }

    #[test]
    fn so_dois_motivos_permitem_nova_tentativa() {
        assert!(pode_tentar_de_novo("auxiliar_nao_subiu") && pode_tentar_de_novo("auxiliar_parou"));
        for m in ["tarefa_nao_iniciou", "fora_do_program_files", "auxiliar_ausente", "pasta_do_app", "caminho_invalido", ""] {
            assert!(!pode_tentar_de_novo(m), "{m}");
        }
    }

    #[test]
    fn estado_vai_para_a_tela_com_o_nome_do_estado() {
        let json = |e: &EstadoSensores| serde_json::to_string(e).unwrap();
        assert_eq!(json(&EstadoSensores::Iniciando), "{\"estado\":\"iniciando\"}");
        assert_eq!(json(&EstadoSensores::Inativo), "{\"estado\":\"inativo\"}");
        assert_eq!(json(&erro("auxiliar_ausente")), "{\"estado\":\"erro\",\"motivo\":\"auxiliar_ausente\"}");
    }

    // ---- Comando e caminhos ----

    #[test]
    fn comando_da_tarefa_usa_caminho_completo_e_argumentos_fixos() {
        let (exe, args) = montar_comando_tarefa("C:\\Windows").unwrap();
        assert_eq!(exe, "C:\\Windows\\System32\\schtasks.exe");
        assert_eq!(args, ["/run", "/tn", "OtimizaAi-Sensores"]);
        assert_eq!(montar_comando_tarefa("D:\\WIN\\").unwrap().0, "D:\\WIN\\System32\\schtasks.exe");
    }

    #[test]
    fn comando_da_tarefa_recusa_raiz_estranha() {
        for ruim in ["", "windows", "C:", "C:\\a\"b", "C:\\a\nb", "System32"] {
            assert!(montar_comando_tarefa(ruim).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn saida_fica_na_pasta_protegida_do_program_data() {
        assert_eq!(caminho_da_saida("C:\\ProgramData").unwrap(), PathBuf::from("C:\\ProgramData\\OtimizaAi\\sensores\\sensores.json"));
        assert_eq!(caminho_da_saida("C:\\ProgramData\\").unwrap(), PathBuf::from("C:\\ProgramData\\OtimizaAi\\sensores\\sensores.json"));
        assert!(caminho_da_saida("ProgramData").is_err());
        assert!(caminho_da_saida("C:\\x\ny").is_err());
    }

    #[test]
    fn nome_da_tarefa_bate_com_o_do_instalador() {
        let nsh = include_str!("../../instalador-hooks.nsh");
        assert!(nsh.contains(&format!("\"{NOME_TAREFA}\"")), "o .nsh precisa usar o mesmo nome da tarefa");
        assert!(nsh.contains("sensores-helper\\sensores-helper.exe"));
        assert!(nsh.contains("HighestAvailable"));
        assert!(nsh.contains("<Triggers />"), "tarefa sem gatilho");
        assert!(!nsh.contains("<Triggers>"), "tarefa sem gatilho");
        assert!(nsh.contains("$PROGRAMFILES64") && nsh.contains("$PROGRAMFILES\\"), "guarda de Program Files");
        assert!(nsh.contains("ReadEnvStr $R0 ProgramData"), "pasta do ProgramData vem da variável de ambiente");
        assert!(!nsh.contains("COMMONPROGRAMDATA"), "$COMMONPROGRAMDATA não existe no NSIS");
        assert!(nsh.contains("\"\\..\\\""), "recusa caminho com \\..\\ na instalação");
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
}
