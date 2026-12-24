mod alertas;
mod atualizacao;
mod coleta;
mod dns;
mod drivers;
mod explorar;
mod historico;
mod health;
pub mod jogos;
mod limiares;
mod limpeza;
mod otimizacoes;
mod pagefile;
mod rede_ativa;
mod tema;

use health::{EntradaHealth, ResultadoHealth};
use coleta::coletor::{Coletor, Leituras};
use coleta::cpu::MetricaCpu;
use coleta::disco::MetricaDisco;
use coleta::gpu::MetricaGpu;
use coleta::ram::MetricaRam;
use coleta::rede::MetricaRede;
use historico::db::{Db, HoraHistorico, PontoHistorico};
use historico::gravacao;
use limiares::Limiares;
use explorar::comandos::EstadoExplorar;
use limpeza::comandos::EstadoLimpeza;
use otimizacoes::avancado::comandos::EstadoAvancado;
use otimizacoes::modo_minimo::comandos::EstadoModoMinimo;
use otimizacoes::comandos::EstadoOtimizacoes;
use tema::Tema;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Manager, State};

// PREMISSA: 5 s (cinco ciclos de 1 s) tolera um sensor ou disco lento sem alarme falso. Se o
// intervalo de coleta virar configurável (RN01, até 10 s), este limite precisa acompanhar
const VALIDADE_LEITURA: Duration = Duration::from_secs(5);

pub struct EstadoColeta {
    // O Arc interno permite abandonar um coletor preso por leitura travada: quem travou segue
    // com o antigo e a coleta nova pega um coletor novo, sem esperar o lock que nunca solta
    coletor: Mutex<Arc<Mutex<Coletor>>>,
    // Separada do coletor: uma leitura de sensor travada não pode prender os commands
    ultima: Mutex<(Instant, Leituras)>,
    pub db: Mutex<Db>,
    // Limites Críticos em vigor (RN18): a tarefa de coleta lê a cada ciclo, a tela troca
    pub limiares: Mutex<Limiares>,
}

impl EstadoColeta {
    /// Já faz a primeira leitura, para a tela não esperar o primeiro ciclo
    pub fn new(mut coletor: Coletor, db: Db) -> Self {
        let leituras = coletor.ler();
        let limiares = limiares::carregar(&db);
        EstadoColeta {
            coletor: Mutex::new(Arc::new(Mutex::new(coletor))),
            ultima: Mutex::new((Instant::now(), leituras)),
            db: Mutex::new(db),
            limiares: Mutex::new(limiares),
        }
    }

    /// Valida, guarda no banco e só então passa a valer; se falhar, nada muda (RN18).
    /// Com o banco em memória (RN16) o valor vale até fechar o app.
    fn salvar_limiares(&self, novos: Limiares) -> Result<Limiares, String> {
        let db = self.db.lock().unwrap_or_else(|e| e.into_inner());
        limiares::salvar(&db, &novos)?;
        *self.limiares.lock().unwrap_or_else(|e| e.into_inner()) = novos;
        Ok(novos)
    }

    /// Lê o hardware e publica a amostra. Quem chama no ritmo de 1 s é a tarefa periódica.
    pub fn amostrar(&self) -> Leituras {
        // unwrap_or_else recupera mutex envenenado por pânico em outra thread (#3)
        let coletor = self.coletor.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let leituras = coletor.lock().unwrap_or_else(|e| e.into_inner()).ler();
        let mut ultima = self.ultima.lock().unwrap_or_else(|e| e.into_inner());
        *ultima = (Instant::now(), leituras.clone());
        leituras
    }

    /// Troca o coletor depois de um pânico ou travamento na coleta. A última amostra continua e envelhece (RN15)
    fn reiniciar_coletor(&self) {
        let novo = Coletor::new();
        *self.coletor.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(Mutex::new(novo));
    }

    /// Parte da última amostra, sem reler o hardware
    fn atual<T>(&self, agora: Instant, parte: impl FnOnce(&Leituras) -> T) -> Result<T, String> {
        let ultima = self.ultima.lock().unwrap_or_else(|e| e.into_inner());
        let (lida_em, leituras) = &*ultima;
        // Tarefa morta ou travada: erro, para a tela não mostrar valor velho como atual (RN15)
        if agora.saturating_duration_since(*lida_em) > VALIDADE_LEITURA {
            return Err("A coleta parou de responder. Se não voltar em alguns segundos, feche e abra o OtimizaAí.".into());
        }
        Ok(parte(leituras))
    }
}

#[tauri::command]
fn get_metricas_cpu(estado: State<EstadoColeta>) -> Result<MetricaCpu, String> {
    estado.atual(Instant::now(), |l| l.cpu.clone())
}

#[tauri::command]
fn get_metricas_gpu(estado: State<EstadoColeta>) -> Result<MetricaGpu, String> {
    estado.atual(Instant::now(), |l| l.gpu.clone())
}

#[tauri::command]
fn get_metricas_ram(estado: State<EstadoColeta>) -> Result<MetricaRam, String> {
    estado.atual(Instant::now(), |l| l.ram.clone())
}

#[tauri::command]
fn get_metricas_disco(estado: State<EstadoColeta>) -> Result<Vec<MetricaDisco>, String> {
    estado.atual(Instant::now(), |l| l.discos.clone())
}

#[tauri::command]
fn get_metricas_rede(estado: State<EstadoColeta>) -> Result<Vec<MetricaRede>, String> {
    estado.atual(Instant::now(), |l| l.redes.clone())
}

#[tauri::command]
fn get_historico(
    estado: State<EstadoColeta>,
    tipo: String,
    ultimos_segundos: i64,
) -> Result<Vec<PontoHistorico>, String> {
    let db = estado.db.lock().unwrap_or_else(|e| e.into_inner());
    ler_historico(&db, &tipo, ultimos_segundos)
}

fn ler_historico(db: &Db, tipo: &str, ultimos_segundos: i64) -> Result<Vec<PontoHistorico>, String> {
    // A falha sobe para a tela: vazio significa só "sem histórico" (RN14)
    db.consultar(tipo, ultimos_segundos).map_err(|e| e.to_string())
}

/// Últimas 24 h de um tipo resumidas por hora cheia (RN28.8); só leitura, agregada no SQLite.
/// Assíncrono: a agregação varre até ~86 mil linhas e roda fora da thread da interface.
#[tauri::command]
async fn get_historico_horas(app: tauri::AppHandle, tipo: String) -> Result<Vec<HoraHistorico>, String> {
    em_segundo_plano(move || {
        let estado = app.state::<EstadoColeta>();
        ler_horas(&estado, &tipo, agora_unix())
    })
    .await?
}

fn agora_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Segura o lock do banco só dentro desta função síncrona: sem `await` entre ler e soltar
fn ler_horas(estado: &EstadoColeta, tipo: &str, agora: i64) -> Result<Vec<HoraHistorico>, String> {
    let db = estado.db.lock().unwrap_or_else(|e| e.into_inner());
    db.consultar_horas(tipo, agora).map_err(|e| e.to_string())
}

/// Roda a tarefa bloqueante fora da thread que atende a tela
async fn em_segundo_plano<T, F>(tarefa: F) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(tarefa)
        .await
        .map_err(|e| format!("A leitura do histórico parou de forma inesperada: {e}"))
}

/// Aviso de que o histórico não está sendo gravado no disco (RN16); None = tudo certo
struct AvisoHistorico(Option<String>);

#[tauri::command]
fn get_aviso_historico(aviso: State<AvisoHistorico>) -> Option<String> {
    aviso.0.clone()
}

#[tauri::command]
fn get_limiares(estado: State<EstadoColeta>) -> Limiares {
    *estado.limiares.lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command]
fn salvar_limiares(estado: State<EstadoColeta>, limiares: Limiares) -> Result<Limiares, String> {
    estado.salvar_limiares(limiares)
}

#[tauri::command]
fn restaurar_limiares(estado: State<EstadoColeta>) -> Result<Limiares, String> {
    estado.salvar_limiares(Limiares::default())
}

#[tauri::command]
fn get_tema(estado: State<EstadoColeta>) -> Tema {
    tema::carregar(&estado.db.lock().unwrap_or_else(|e| e.into_inner()))
}

#[tauri::command]
fn salvar_tema(estado: State<EstadoColeta>, tema: Tema) -> Result<Tema, String> {
    tema::salvar(&estado.db.lock().unwrap_or_else(|e| e.into_inner()), tema)?;
    Ok(tema)
}

#[tauri::command]
fn calcular_health_score(entrada: EntradaHealth) -> ResultadoHealth {
    health::calcular(&entrada)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Aberto como processo elevado do Avançado (RN24b): executa o pedido e sai, sem abrir janela
    let argumentos: Vec<String> = std::env::args().collect();
    if let Some(codigo) = otimizacoes::avancado::elevacao::tratar_se_elevado(&argumentos, otimizacoes::avancado::registro_da_maquina().as_ref()) {
        std::process::exit(codigo);
    }
    // Aberto como processo elevado do Modo mínimo (RN24d): muda o Start dos serviços pedidos e sai
    if let Some(codigo) = otimizacoes::modo_minimo::elevacao::tratar_se_elevado(&argumentos, otimizacoes::avancado::registro_da_maquina().as_ref(), otimizacoes::modo_minimo::servicos_do_sistema().as_ref()) {
        std::process::exit(codigo);
    }
    // Aberto como processo elevado do DNS (RN24c.2): troca, conta 60 s e sai, sem abrir janela
    let canal_dns = dns::elevado::Canal::do_sistema();
    if let Some(codigo) = dns::elevado::tratar_se_elevado(&argumentos, dns::leitor_do_sistema().as_ref(), dns::aplicador_do_sistema().as_ref(), &canal_dns, &dns::interfaces::TempoReal) {
        std::process::exit(codigo);
    }
    tauri::Builder::default()
        .setup(|app| {
            let caminho = historico::abertura::resolver_caminho(app.path().app_data_dir().ok());
            // Log de erros técnicos das leituras, na mesma pasta do histórico
            if let Some(pasta) = caminho.parent() {
                coleta::registro::iniciar(pasta.to_path_buf());
            }
            // Banco que não abre não derruba o app: segue em memória e a tela avisa (RN16)
            let (db, aviso) = historico::abertura::abrir_ou_memoria(&caminho)?;
            // Purga registros com mais de 24 h ao iniciar (#5)
            let _ = db.purgar_antigos(gravacao::RETENCAO_SEGUNDOS);

            app.manage(AvisoHistorico(aviso));
            // Limpeza interrompida: reconcilia os itens pendentes e apaga o registro com mais de 30 dias (RN23b.4)
            let _ = limpeza::registro::ao_abrir(&db, limpeza::comandos::agora());
            app.manage(EstadoExplorar::default());
            // Registro das otimizações e dos fechamentos: apaga o que passou de 30 dias (RN24a.7)
            let _ = otimizacoes::registro::ao_abrir(&db, otimizacoes::tipos::agora());
            app.manage(EstadoLimpeza::default());
            app.manage(EstadoOtimizacoes::default());
            app.manage(EstadoAvancado::default());
            app.manage(EstadoModoMinimo::default());
            app.manage(dns::servico::EstadoDns::default());
            app.manage(jogos::benchmark::EstadoBenchmark::default());
            app.manage(rede_ativa::comandos::EstadoRedeAtiva::default());
            app.manage(EstadoColeta::new(Coletor::new(), db));
            // Coleta e gravação rodam aqui, não na UI: o WebView atrasa timers sem foco
            gravacao::iniciar(app.handle().clone());
            Ok(())
        })
        .plugin(tauri_plugin_notification::init())
        // Só para o seletor de pasta do Explorar disco (D-038)
        .plugin(tauri_plugin_dialog::init())
        // Só abrir página oficial de driver no navegador (D-058); o escopo está em capabilities/default.json
        .plugin(tauri_plugin_opener::init())
        // Atualização pelas Releases do GitHub (D-086): endpoint e chave pública fixos no tauri.conf.json
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_metricas_cpu,
            get_metricas_gpu,
            get_metricas_ram,
            get_metricas_disco,
            get_metricas_rede,
            get_historico,
            get_historico_horas,
            get_aviso_historico,
            get_limiares,
            salvar_limiares,
            restaurar_limiares,
            get_tema,
            salvar_tema,
            atualizacao::get_config_atualizacao,
            atualizacao::salvar_config_atualizacao,
            atualizacao::get_bloqueio_atualizacao,
            atualizacao::reiniciar_app,
            calcular_health_score,
            explorar::comandos::iniciar_varredura,
            explorar::comandos::continuar_varredura,
            explorar::comandos::cancelar_varredura,
            explorar::comandos::explorar_nivel,
            explorar::comandos::get_recentes_explorar,
            explorar::comandos::get_atalhos_explorar,
            explorar::comandos::mostrar_no_explorador,
            explorar::comandos::abrir_ajustes_privacidade,
            jogos::comandos::buscar_jogos,
            jogos::comandos::listar_placas,
            jogos::comandos::avaliar_jogo,
            jogos::comandos::get_plataforma,
            jogos::benchmark::get_jogos_detectados,
            jogos::benchmark::get_jogos_benchmark,
            jogos::benchmark::verificar_presentmon,
            jogos::benchmark::iniciar_medicao,
            jogos::benchmark::get_progresso_medicao,
            jogos::benchmark::cancelar_medicao,
            jogos::benchmark::get_resultado_benchmark,
            jogos::benchmark::get_precisao_estimativa,
            limpeza::comandos::gerar_plano_limpeza,
            limpeza::comandos::executar_limpeza,
            limpeza::comandos::desfazer_limpeza,
            limpeza::comandos::apagar_de_vez_limpeza,
            limpeza::comandos::get_historico_limpeza,
            limpeza::comandos::get_config_limpeza_automatica,
            limpeza::comandos::salvar_config_limpeza_automatica,
            limpeza::comandos::verificar_aviso_limpeza,
            otimizacoes::comandos::get_ajustes,
            otimizacoes::comandos::aplicar_ajuste,
            otimizacoes::comandos::get_inicializacao,
            otimizacoes::comandos::aplicar_inicializacao,
            otimizacoes::comandos::desfazer_otimizacao,
            otimizacoes::comandos::desfazer_lote_otimizacao,
            otimizacoes::comandos::get_historico_otimizacoes,
            otimizacoes::comandos::get_historico_fechamentos,
            otimizacoes::comandos::get_lista_ram,
            otimizacoes::comandos::get_consumidores_ram,
            otimizacoes::comandos::fechar_programas,
            otimizacoes::comandos::get_fase_ram,
            otimizacoes::comandos::get_diagnostico_memoria,
            otimizacoes::avancado::comandos::get_avancado,
            otimizacoes::avancado::comandos::planejar_avancado,
            otimizacoes::avancado::comandos::confirmar_plano_avancado,
            otimizacoes::avancado::comandos::executar_plano_avancado,
            otimizacoes::avancado::comandos::get_fase_avancado,
            otimizacoes::modo_minimo::comandos::get_modo_minimo,
            otimizacoes::modo_minimo::comandos::planejar_modo_minimo,
            otimizacoes::modo_minimo::comandos::planejar_desfazer_modo_minimo,
            otimizacoes::modo_minimo::comandos::confirmar_plano_modo_minimo,
            otimizacoes::modo_minimo::comandos::executar_plano_modo_minimo,
            otimizacoes::modo_minimo::comandos::get_fase_modo_minimo,
            drivers::comandos::get_drivers,
            pagefile::comandos::get_pagefile,
            rede_ativa::comandos::testar_ping,
            rede_ativa::comandos::cancelar_ping,
            rede_ativa::comandos::testar_download,
            rede_ativa::comandos::cancelar_download,
            dns::comandos::get_dns,
            dns::comandos::trocar_dns,
            dns::comandos::manter_dns,
            dns::comandos::voltar_dns,
            dns::comandos::desfazer_dns,
            dns::comandos::dispensar_dns,
            coleta::sensores_helper::get_estado_sensores,
            coleta::sensores_helper::ativar_sensores,
            coleta::sensores_helper::desativar_sensores
        ])
        .build(tauri::generate_context!())
        .unwrap_or_else(|e| {
            // Sem janela para avisar: a mensagem vai para o terminal e o app encerra com código de erro
            eprintln!("O OtimizaAí não conseguiu iniciar: {e}");
            std::process::exit(1);
        })
        .run(|_app, evento| {
            // Fechar o app pede ao auxiliar de sensores (RN30) que saia; ele também sai sozinho se o app morrer
            if let tauri::RunEvent::Exit = evento {
                coleta::sensores_helper::parar_ao_fechar();
            }
        });
}

#[cfg(test)]
mod tests_historico {
    use super::*;

    #[test]
    fn ler_historico_devolve_erro_quando_o_banco_falha() {
        let caminho = std::env::temp_dir()
            .join(format!("otimizaai-teste-leitura-{}.db", std::process::id()));
        let db = Db::abrir(&caminho).unwrap();
        let vazio = ler_historico(&db, "cpu_uso", 60);
        // Outra conexão apaga a tabela: a leitura seguinte falha de verdade
        rusqlite::Connection::open(&caminho)
            .unwrap()
            .execute_batch("DROP TABLE metricas")
            .unwrap();

        let falha = ler_historico(&db, "cpu_uso", 60);
        let _ = std::fs::remove_file(&caminho);

        assert!(vazio.unwrap().is_empty());
        assert!(falha.unwrap_err().contains("metricas"));
    }
}

#[cfg(test)]
mod tests_historico_horas {
    use super::*;
    use std::path::Path;

    fn estado() -> Arc<EstadoColeta> {
        Arc::new(EstadoColeta::new(Coletor::new(), Db::abrir(Path::new(":memory:")).unwrap()))
    }

    #[test]
    fn ler_horas_so_le_e_recusa_tipo_fora_da_lista() {
        let estado = estado();
        assert!(ler_horas(&estado, "cpu_uso", 1_800_000_000).unwrap().is_empty());
        let erro = ler_horas(&estado, "cpu_uso' OR '1'='1", 1_800_000_000).unwrap_err();
        assert!(erro.contains("desconhecido"));
    }

    #[tokio::test]
    async fn leitura_roda_fora_da_thread_que_chamou_e_devolve_o_resultado() {
        let estado = estado();
        let chamadora = std::thread::current().id();
        let dentro = estado.clone();
        let (thread, horas) = em_segundo_plano(move || {
            (std::thread::current().id(), ler_horas(&dentro, "cpu_uso", 1_800_000_000))
        })
        .await
        .unwrap();
        assert_ne!(thread, chamadora);
        assert!(horas.unwrap().is_empty());
    }

    #[tokio::test]
    async fn erro_da_leitura_chega_ao_chamador() {
        let estado = estado();
        let r = em_segundo_plano(move || ler_horas(&estado, "tipo_invalido", 1_800_000_000)).await.unwrap();
        assert!(r.is_err());
    }

    #[tokio::test]
    async fn tarefa_que_entra_em_panico_vira_erro_em_vez_de_derrubar_o_command() {
        let r = em_segundo_plano(|| -> i32 { panic!("falha simulada") }).await;
        assert!(r.unwrap_err().contains("parou de forma inesperada"));
    }
}

#[cfg(test)]
mod tests_leitura {
    use super::*;
    use std::path::Path;

    fn estado() -> EstadoColeta {
        EstadoColeta::new(Coletor::new(), Db::abrir(Path::new(":memory:")).unwrap())
    }

    fn lida_em(estado: &EstadoColeta) -> Instant {
        estado.ultima.lock().unwrap().0
    }

    fn ram_total(estado: &EstadoColeta, agora: Instant) -> Result<u64, String> {
        estado.atual(agora, |l| l.ram.total_mb)
    }

    #[test]
    fn atual_reaproveita_a_amostra_sem_reler() {
        let estado = estado();
        // Marca impossível: se `atual` relesse o hardware, ela sumiria
        estado.ultima.lock().unwrap().1.ram.total_mb = u64::MAX;

        assert_eq!(ram_total(&estado, lida_em(&estado)), Ok(u64::MAX));
        assert_ne!(estado.amostrar().ram.total_mb, u64::MAX);
        assert_ne!(ram_total(&estado, lida_em(&estado)), Ok(u64::MAX));
    }

    #[test]
    fn ha_leitura_antes_do_primeiro_ciclo() {
        let estado = estado();
        assert!(ram_total(&estado, lida_em(&estado)).unwrap() > 0);
    }

    #[test]
    fn leitura_velha_e_falha_da_coleta_ate_a_proxima_amostra() {
        let estado = estado();
        let lida = lida_em(&estado);

        // RN15: até 5 s é atraso tolerado; passou disso, a coleta parou
        assert!(ram_total(&estado, lida + Duration::from_secs(5)).is_ok());
        let depois = lida + Duration::from_millis(5001);
        assert!(ram_total(&estado, depois).unwrap_err().contains("coleta"));

        std::thread::sleep(Duration::from_millis(10));
        estado.amostrar();
        assert!(ram_total(&estado, lida + Duration::from_secs(5)).is_ok());
    }

    #[test]
    fn volta_a_amostrar_depois_de_um_panico_com_o_coletor_preso() {
        let estado = estado();
        let falha = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let coletor = estado.coletor.lock().unwrap().clone();
            let _preso = coletor.lock().unwrap();
            panic!("sensor falhou (de propósito, no teste)");
        }));
        assert!(falha.is_err());

        estado.reiniciar_coletor();

        assert!(estado.amostrar().ram.total_mb > 0);
    }

    #[test]
    fn coleta_nova_nao_espera_o_coletor_travado() {
        let estado = estado();
        let coletor = estado.coletor.lock().unwrap().clone();
        // Leitura de sensor que não volta, sem pânico: o lock nunca é solto
        let _preso = coletor.lock().unwrap();

        estado.reiniciar_coletor();

        assert!(estado.amostrar().ram.total_mb > 0);
    }

    #[test]
    fn coleta_travada_nao_prende_a_consulta() {
        let estado = estado();
        let lida = lida_em(&estado);
        // Leitura de sensor que não volta: o coletor fica preso com a tarefa
        let coletor = estado.coletor.lock().unwrap().clone();
        let _preso = coletor.lock().unwrap();

        assert!(ram_total(&estado, lida).is_ok());
        assert!(ram_total(&estado, lida + Duration::from_secs(60)).is_err());
    }
}

#[cfg(test)]
mod tests_limiares {
    use super::*;
    use std::path::Path;

    fn estado() -> EstadoColeta {
        EstadoColeta::new(Coletor::new(), Db::abrir(Path::new(":memory:")).unwrap())
    }

    fn em_vigor(estado: &EstadoColeta) -> Limiares {
        *estado.limiares.lock().unwrap()
    }

    #[test]
    fn salvar_passa_a_valer_e_vai_para_o_banco() {
        let estado = estado();
        let novos = Limiares { cpu_uso: 80.0, ..Limiares::default() };

        assert_eq!(estado.salvar_limiares(novos), Ok(novos));

        assert_eq!(em_vigor(&estado), novos);
        assert_eq!(limiares::carregar(&estado.db.lock().unwrap()), novos);
    }

    #[test]
    fn valor_recusado_nao_muda_o_que_estava_em_vigor() {
        let estado = estado();
        let valido = Limiares { ram_uso: 80.0, ..Limiares::default() };
        estado.salvar_limiares(valido).unwrap();

        let erro = estado.salvar_limiares(Limiares { ram_uso: 70.0, ..valido }).unwrap_err();

        assert!(erro.contains("maior que o de atenção"));
        assert_eq!(em_vigor(&estado), valido);
        assert_eq!(limiares::carregar(&estado.db.lock().unwrap()), valido);
    }

    #[test]
    fn restaurar_padrao_volta_ao_padrao_e_guarda() {
        let estado = estado();
        estado.salvar_limiares(Limiares { disco_uso: 85.0, ..Limiares::default() }).unwrap();

        assert_eq!(estado.salvar_limiares(Limiares::default()), Ok(Limiares::default()));

        assert_eq!(em_vigor(&estado), Limiares::default());
        assert_eq!(limiares::carregar(&estado.db.lock().unwrap()), Limiares::default());
    }

    #[test]
    fn ao_iniciar_le_o_que_estava_guardado() {
        let db = Db::abrir(Path::new(":memory:")).unwrap();
        let guardados = Limiares { gpu_temperatura: 92.0, ..Limiares::default() };
        limiares::salvar(&db, &guardados).unwrap();

        let estado = EstadoColeta::new(Coletor::new(), db);

        assert_eq!(em_vigor(&estado), guardados);
    }
}
