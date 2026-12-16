//! Estatísticas de FPS a partir do CSV do PresentMon (RN25). Só funções puras: ler o CSV, calcular
//! média, 1% low e percentis. Quem executa o PresentMon é `benchmark`.
//!
//! O CSV do PresentMon 2.x traz uma linha por quadro; o tempo de quadro está na coluna
//! `MsBetweenPresents`, em milissegundos (documentação do console do PresentMon 2.6.1).

use serde::Serialize;

/// Nome da coluna do tempo entre dois quadros no CSV
const COLUNA_TEMPO: &str = "MsBetweenPresents";

/// Pontos do gráfico "frame time ao longo da medição"
const PONTOS_DA_SERIE: usize = 60;

/// Abaixo disto a medição não tem estatística que se aproveite
const MIN_QUADROS: usize = 30;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estatisticas {
    pub quadros: u32,
    pub media_fps: f64,
    /// FPS do quadro no percentil 99 do tempo de quadro: o "1% low"
    pub low1_fps: f64,
    pub frame_time_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    /// Tempo de quadro médio por trecho da medição, em ordem
    pub serie_ms: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroCsv {
    SemCabecalho,
    SemColuna,
    QuadrosDemais,
}

impl ErroCsv {
    pub fn texto(&self) -> &'static str {
        match self {
            ErroCsv::SemCabecalho => "O arquivo de medição veio vazio.",
            ErroCsv::SemColuna => "O arquivo de medição não tem a coluna de tempo de quadro (MsBetweenPresents).",
            ErroCsv::QuadrosDemais => "A medição teve poucos quadros para calcular o resultado. O jogo precisa estar desenhando na tela durante os 60 s.",
        }
    }
}

/// Tempos de quadro (ms) do CSV. Linha inválida, "NA" ou tempo não positivo é ignorada
pub fn tempos_de_quadro(csv: &str) -> Result<Vec<f64>, ErroCsv> {
    let mut linhas = csv.lines();
    let cabecalho = linhas.next().filter(|l| !l.trim().is_empty()).ok_or(ErroCsv::SemCabecalho)?;
    let coluna = cabecalho
        .trim_start_matches('\u{feff}')
        .split(',')
        .position(|c| c.trim().eq_ignore_ascii_case(COLUNA_TEMPO))
        .ok_or(ErroCsv::SemColuna)?;
    Ok(linhas
        .filter_map(|l| l.split(',').nth(coluna))
        .filter_map(|v| v.trim().parse::<f64>().ok())
        .filter(|ms| ms.is_finite() && *ms > 0.0)
        .collect())
}

/// Percentil por posto mais próximo (nearest-rank) sobre valores já em ordem crescente
pub fn percentil(ordenados: &[f64], p: f64) -> Option<f64> {
    if ordenados.is_empty() || !(0.0..=100.0).contains(&p) {
        return None;
    }
    let posto = ((p / 100.0) * ordenados.len() as f64).ceil().max(1.0) as usize;
    ordenados.get(posto - 1).copied()
}

fn serie(tempos: &[f64]) -> Vec<f64> {
    let balde = tempos.len().div_ceil(PONTOS_DA_SERIE).max(1);
    tempos.chunks(balde).map(|c| c.iter().sum::<f64>() / c.len() as f64).collect()
}

pub fn estatisticas(csv: &str) -> Result<Estatisticas, ErroCsv> {
    let tempos = tempos_de_quadro(csv)?;
    if tempos.len() < MIN_QUADROS {
        return Err(ErroCsv::QuadrosDemais);
    }
    let soma: f64 = tempos.iter().sum();
    let mut ordenados = tempos.clone();
    ordenados.sort_by(f64::total_cmp);
    let p95 = percentil(&ordenados, 95.0).ok_or(ErroCsv::QuadrosDemais)?;
    let p99 = percentil(&ordenados, 99.0).ok_or(ErroCsv::QuadrosDemais)?;
    Ok(Estatisticas {
        quadros: tempos.len() as u32,
        // Média de FPS = quadros por segundo de verdade (não a média dos FPS de cada quadro)
        media_fps: tempos.len() as f64 / soma * 1000.0,
        low1_fps: 1000.0 / p99,
        frame_time_ms: soma / tempos.len() as f64,
        p95_ms: p95,
        p99_ms: p99,
        serie_ms: serie(&tempos),
    })
}

/// FPS dos últimos quadros lidos, para o "FPS agora" enquanto o CSV ainda está sendo escrito
pub fn fps_agora(csv: &str) -> Option<f64> {
    let tempos = tempos_de_quadro(csv).ok()?;
    let ultimos = &tempos[tempos.len().saturating_sub(60)..];
    (!ultimos.is_empty()).then(|| ultimos.len() as f64 / ultimos.iter().sum::<f64>() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CSV fictício no formato do PresentMon: `n` quadros, cada tempo vem de `f(i)`
    fn csv(n: usize, f: impl Fn(usize) -> f64) -> String {
        let mut s = String::from("Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,MsBetweenPresents,MsInPresentAPI\n");
        for i in 0..n {
            s += &format!("jogo_ficticio.exe,1234,0x1,DXGI,0,{:.4},0.2\n", f(i));
        }
        s
    }

    #[test]
    fn media_e_quadros_com_tempo_constante() {
        let e = estatisticas(&csv(600, |_| 16.6667)).unwrap();
        assert_eq!(e.quadros, 600);
        assert!((e.media_fps - 60.0).abs() < 0.01, "{}", e.media_fps);
        assert!((e.low1_fps - 60.0).abs() < 0.01);
        assert!((e.frame_time_ms - 16.6667).abs() < 1e-6);
    }

    #[test]
    fn um_porcento_low_pega_os_piores_quadros() {
        // 98 quadros de 10 ms e 2 de 50 ms: o p99 cai no quadro lento
        let e = estatisticas(&csv(100, |i| if i < 2 { 50.0 } else { 10.0 })).unwrap();
        assert_eq!(e.p99_ms, 50.0);
        assert_eq!(e.p95_ms, 10.0);
        assert!((e.low1_fps - 20.0).abs() < 1e-9);
        // média = 100 quadros / (98*10 + 100) ms
        assert!((e.media_fps - 100.0 / 1080.0 * 1000.0).abs() < 1e-9);
    }

    #[test]
    fn percentil_nearest_rank_e_limites() {
        let v = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(percentil(&v, 50.0), Some(3.0));
        assert_eq!(percentil(&v, 100.0), Some(5.0));
        assert_eq!(percentil(&v, 0.0), Some(1.0));
        assert_eq!(percentil(&v, 99.0), Some(5.0));
        assert_eq!(percentil(&[], 50.0), None);
        assert_eq!(percentil(&v, -1.0), None);
        assert_eq!(percentil(&v, 100.5), None);
        assert_eq!(percentil(&v, f64::NAN), None);
    }

    #[test]
    fn linhas_invalidas_sao_ignoradas() {
        let mut texto = csv(40, |_| 20.0);
        texto += "jogo.exe,1,0x1,DXGI,0,NA,0.1\njogo.exe,1,0x1,DXGI,0,abc,0.1\njogo.exe,1,0x1,DXGI,0,-3,0.1\njogo.exe,1,0x1,DXGI,0,0,0.1\njogo.exe,1\n\n";
        let e = estatisticas(&texto).unwrap();
        assert_eq!(e.quadros, 40);
        assert!((e.media_fps - 50.0).abs() < 1e-9);
    }

    #[test]
    fn csv_recusado() {
        assert_eq!(estatisticas("").unwrap_err(), ErroCsv::SemCabecalho);
        assert_eq!(estatisticas("\n\n").unwrap_err(), ErroCsv::SemCabecalho);
        assert_eq!(estatisticas("Application,ProcessID\njogo.exe,1\n").unwrap_err(), ErroCsv::SemColuna);
        assert_eq!(estatisticas(&csv(29, |_| 16.0)).unwrap_err(), ErroCsv::QuadrosDemais);
        assert_eq!(estatisticas(&csv(0, |_| 16.0)).unwrap_err(), ErroCsv::QuadrosDemais);
        assert!(estatisticas(&csv(30, |_| 16.0)).is_ok());
    }

    #[test]
    fn cabecalho_com_marca_de_ordem_de_bytes() {
        let texto = format!("\u{feff}{}", csv(40, |_| 25.0));
        assert!((estatisticas(&texto).unwrap().media_fps - 40.0).abs() < 1e-9);
    }

    #[test]
    fn serie_tem_no_maximo_o_limite_de_pontos() {
        let e = estatisticas(&csv(1000, |i| 10.0 + (i / 100) as f64)).unwrap();
        assert!(e.serie_ms.len() <= PONTOS_DA_SERIE && e.serie_ms.len() >= PONTOS_DA_SERIE / 2);
        assert!(e.serie_ms.first().unwrap() < e.serie_ms.last().unwrap());
        let curta = estatisticas(&csv(30, |_| 10.0)).unwrap();
        assert_eq!(curta.serie_ms.len(), 30);
    }

    #[test]
    fn fps_agora_usa_os_ultimos_quadros() {
        let mut texto = csv(100, |_| 100.0);
        texto += &csv(60, |_| 10.0)[csv(0, |_| 0.0).len()..];
        assert!((fps_agora(&texto).unwrap() - 100.0).abs() < 1e-6);
        assert_eq!(fps_agora("Application\n"), None);
        assert_eq!(fps_agora(""), None);
    }
}
