//! Estatística do ping (RN08a). Puro: recebe o tempo de cada amostra em ms (`None` = sem resposta).

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resumo {
    /// `None` quando nenhuma amostra respondeu
    pub mediana_ms: Option<f64>,
    /// Média da diferença absoluta entre amostras consecutivas que responderam; `None` com menos de 2
    pub jitter_ms: Option<f64>,
    /// 0 a 100
    pub perda_pct: f64,
    /// Quantas amostras foram tentadas
    pub amostras: usize,
    pub respondidas: usize,
}

use serde::Serialize;

pub fn resumir(amostras: &[Option<f64>]) -> Resumo {
    let tempos: Vec<f64> = amostras.iter().flatten().copied().collect();
    let total = amostras.len();
    let perdidas = total - tempos.len();

    let mediana_ms = if tempos.is_empty() {
        None
    } else {
        let mut ordenado = tempos.clone();
        ordenado.sort_by(f64::total_cmp);
        let meio = ordenado.len() / 2;
        Some(if ordenado.len() % 2 == 0 { (ordenado[meio - 1] + ordenado[meio]) / 2.0 } else { ordenado[meio] })
    };

    // PREMISSA: com perda no meio, "consecutivas" são as vizinhas entre as que responderam
    let jitter_ms = if tempos.len() < 2 {
        None
    } else {
        let soma: f64 = tempos.windows(2).map(|p| (p[1] - p[0]).abs()).sum();
        Some(soma / (tempos.len() - 1) as f64)
    };

    Resumo {
        mediana_ms,
        jitter_ms,
        perda_pct: if total == 0 { 0.0 } else { perdidas as f64 * 100.0 / total as f64 },
        amostras: total,
        respondidas: tempos.len(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perto(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|v| (v - b).abs() < 1e-9)
    }

    #[test]
    fn caso_normal_mediana_jitter_e_sem_perda() {
        // ordenado: 10 12 14 16 -> mediana 13; saltos 2, 4, 2 -> jitter 8/3
        let r = resumir(&[Some(10.0), Some(12.0), Some(16.0), Some(14.0)]);
        assert!(perto(r.mediana_ms, 13.0));
        assert!(perto(r.jitter_ms, 8.0 / 3.0));
        assert_eq!((r.perda_pct, r.amostras, r.respondidas), (0.0, 4, 4));
    }

    #[test]
    fn mediana_de_quantidade_impar_e_a_do_meio() {
        let r = resumir(&[Some(30.0), Some(10.0), Some(20.0)]);
        assert!(perto(r.mediana_ms, 20.0));
    }

    #[test]
    fn amostra_unica_tem_mediana_mas_nao_jitter() {
        let r = resumir(&[Some(18.0)]);
        assert!(perto(r.mediana_ms, 18.0));
        assert_eq!(r.jitter_ms, None);
        assert_eq!(r.perda_pct, 0.0);
    }

    #[test]
    fn perda_total_nao_inventa_numero() {
        let r = resumir(&[None; 10]);
        assert_eq!((r.mediana_ms, r.jitter_ms), (None, None));
        assert_eq!((r.perda_pct, r.amostras, r.respondidas), (100.0, 10, 0));
    }

    #[test]
    fn perda_parcial_ignora_as_perdidas_no_jitter() {
        let r = resumir(&[Some(10.0), None, Some(20.0), None]);
        assert_eq!(r.perda_pct, 50.0);
        assert!(perto(r.jitter_ms, 10.0));
        assert!(perto(r.mediana_ms, 15.0));
    }

    #[test]
    fn lista_vazia_nao_quebra() {
        let r = resumir(&[]);
        assert_eq!((r.mediana_ms, r.jitter_ms, r.perda_pct, r.amostras), (None, None, 0.0, 0));
    }
}
