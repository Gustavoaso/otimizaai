//! Fluxo do benchmark (RN25) de ponta a ponta, sem PresentMon real e sem rede: CSV fictício de
//! saída do PresentMon -> média e 1% low -> medição gravada -> par antes/depois.

use otimizaai_lib::jogos::armazenamento::{antes_depois, Momento, TABELAS};
use otimizaai_lib::jogos::benchmark::concluir;
use otimizaai_lib::jogos::catalogo::jogo_por_id;
use otimizaai_lib::jogos::medicao::estatisticas;
use rusqlite::Connection;

const ANTES: &str = include_str!("fixtures/presentmon_antes.csv");
const DEPOIS: &str = include_str!("fixtures/presentmon_depois.csv");

fn conexao() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(TABELAS).unwrap();
    c
}

#[test]
fn csv_do_presentmon_vira_media_e_um_porcento_low() {
    // 98 quadros de 10 ms e 2 de 50 ms (linhas "NA", zero e quebrada são ignoradas)
    let e = estatisticas(ANTES).unwrap();
    assert_eq!(e.quadros, 100);
    assert!((e.media_fps - 100.0 / 1080.0 * 1000.0).abs() < 1e-9);
    assert!((e.low1_fps - 20.0).abs() < 1e-9);
    assert!((e.p99_ms - 50.0).abs() < 1e-9);
    assert!((e.frame_time_ms - 10.8).abs() < 1e-9);
}

#[test]
fn medir_antes_e_depois_gera_o_resultado_com_ganho() {
    let conn = conexao();
    let jogo = jogo_por_id("cyberpunk-2077").unwrap();
    let antes = concluir(&conn, jogo, Momento::Antes, ANTES, 1_700_000_000).unwrap();
    let depois = concluir(&conn, jogo, Momento::Depois, DEPOIS, 1_700_000_600).unwrap();

    // RN26: sem medição própria curada, nada de faixa de FPS
    assert_eq!((antes.faixa_min, antes.faixa_max), (None, None));
    assert!(depois.media_fps > antes.media_fps);
    assert!(depois.low1_fps > antes.low1_fps);

    let par = antes_depois(&conn, jogo.id).unwrap().unwrap();
    assert_eq!(par.antes, antes);
    assert_eq!(par.depois, Some(depois));
}

#[test]
fn csv_com_poucos_quadros_nao_grava_nada() {
    let conn = conexao();
    let jogo = jogo_por_id("cyberpunk-2077").unwrap();
    let curto = "Application,MsBetweenPresents\njogo-ficticio.exe,10\n";
    assert!(concluir(&conn, jogo, Momento::Antes, curto, 1_700_000_000).is_err());
    assert!(antes_depois(&conn, jogo.id).unwrap().is_none());
}
