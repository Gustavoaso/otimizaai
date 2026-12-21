//! Conta do speed test (RN08a, D-077). Puro, sem rede: recebe quanto chegou em cada janela
//! (normalmente 1 s) e devolve a velocidade sustentada e o pico.

/// Quantos dos melhores segundos entram na média do pico
const MELHORES_PARA_PICO: usize = 3;

/// Bytes recebidos (somando todas as conexões) durante `segundos`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Janela {
    pub bytes: u64,
    pub segundos: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResumoVelocidade {
    /// Mediana dos Mbps de cada janela depois do aquecimento
    pub sustentada_mbps: f64,
    /// Média dos 3 melhores segundos (ou de todos, se houver menos de 3); nunca abaixo da sustentada
    pub pico_mbps: f64,
    /// Soma da duração das janelas que entraram na conta (sem o aquecimento)
    pub segundos: f64,
    pub janelas: usize,
}

/// Megabits por segundo (decimal, como o resto da tela). `None` sem tempo ou com tempo inválido
pub fn calcular_mbps(bytes: u64, segundos: f64) -> Option<f64> {
    if !segundos.is_finite() || segundos <= 0.0 {
        return None;
    }
    Some(bytes as f64 * 8.0 / segundos / 1_000_000.0)
}

/// O total baixado já chegou ao teto de proteção?
pub fn passou_do_teto(total_bytes: u64, teto_bytes: u64) -> bool {
    total_bytes >= teto_bytes
}

/// Descarta as `aquecimento` primeiras janelas (slow start) e ignora as de duração inválida.
/// `None` se não sobrar nenhuma janela válida: não há o que medir.
pub fn resumir(janelas: &[Janela], aquecimento: usize) -> Option<ResumoVelocidade> {
    let validas: Vec<(f64, f64)> = janelas
        .iter()
        .skip(aquecimento)
        .filter_map(|j| calcular_mbps(j.bytes, j.segundos).map(|m| (m, j.segundos)))
        .collect();
    if validas.is_empty() {
        return None;
    }

    let mut mbps: Vec<f64> = validas.iter().map(|(m, _)| *m).collect();
    mbps.sort_by(f64::total_cmp);
    let meio = mbps.len() / 2;
    let sustentada_mbps = if mbps.len() % 2 == 0 { (mbps[meio - 1] + mbps[meio]) / 2.0 } else { mbps[meio] };

    let n = mbps.len().min(MELHORES_PARA_PICO);
    // `max`: a soma de floats iguais dividida por n pode sair 1 ulp abaixo da mediana
    let pico_mbps = (mbps[mbps.len() - n..].iter().sum::<f64>() / n as f64).max(sustentada_mbps);

    Some(ResumoVelocidade { sustentada_mbps, pico_mbps, segundos: validas.iter().map(|(_, s)| s).sum(), janelas: validas.len() })
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Janela de 1 s que corresponde a `mbps` megabits
    fn j(mbps: f64) -> Janela {
        Janela { bytes: (mbps * 1_000_000.0 / 8.0) as u64, segundos: 1.0 }
    }

    fn perto(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn mbps_caso_normal_e_limites() {
        // 12,5 MB em 1 s = 100 Mbps
        assert_eq!(calcular_mbps(12_500_000, 1.0), Some(100.0));
        assert_eq!(calcular_mbps(1_000_000, 2.0), Some(4.0));
        assert_eq!(calcular_mbps(0, 5.0), Some(0.0));
    }

    #[test]
    fn mbps_recusa_tempo_invalido() {
        assert_eq!(calcular_mbps(1000, 0.0), None);
        assert_eq!(calcular_mbps(1000, -1.0), None);
        assert_eq!(calcular_mbps(1000, f64::NAN), None);
        assert_eq!(calcular_mbps(1000, f64::INFINITY), None);
    }

    #[test]
    fn teto_vale_a_partir_do_valor_exato() {
        assert!(!passou_do_teto(1_999_999_999, 2_000_000_000));
        assert!(passou_do_teto(2_000_000_000, 2_000_000_000));
        assert!(passou_do_teto(2_500_000_000, 2_000_000_000));
    }

    #[test]
    fn aquecimento_e_descartado_mesmo_sendo_o_mais_lento_ou_o_mais_rapido() {
        // 1ª janela fica de fora: 50 (lenta) não puxa a mediana para baixo, 900 não vira pico
        let r = resumir(&[j(50.0), j(400.0), j(420.0), j(440.0)], 1).unwrap();
        assert!(perto(r.sustentada_mbps, 420.0));
        assert!(perto(r.pico_mbps, 420.0));
        assert_eq!(r.janelas, 3);
        let r = resumir(&[j(900.0), j(400.0), j(420.0), j(440.0)], 1).unwrap();
        assert!(perto(r.sustentada_mbps, 420.0));
        assert!(r.pico_mbps < 900.0);
    }

    #[test]
    fn sustentada_e_a_mediana_e_ignora_um_pico_isolado() {
        // ordenado: 100 100 100 100 900 -> mediana 100; pico = média de 100, 100, 900
        let r = resumir(&[j(1.0), j(100.0), j(900.0), j(100.0), j(100.0), j(100.0)], 1).unwrap();
        assert!(perto(r.sustentada_mbps, 100.0));
        assert!(perto(r.pico_mbps, (100.0 + 100.0 + 900.0) / 3.0));
    }

    #[test]
    fn quantidade_par_tira_a_media_dos_dois_do_meio() {
        let r = resumir(&[j(100.0), j(200.0), j(300.0), j(400.0)], 0).unwrap();
        assert!(perto(r.sustentada_mbps, 250.0));
        assert!(perto(r.pico_mbps, 300.0));
    }

    #[test]
    fn com_menos_de_tres_janelas_o_pico_usa_as_que_tem_e_nunca_fica_abaixo_da_sustentada() {
        let r = resumir(&[j(10.0), j(100.0), j(300.0)], 1).unwrap();
        assert!(perto(r.sustentada_mbps, 200.0));
        assert!(perto(r.pico_mbps, 200.0));
        let r = resumir(&[j(7.0)], 0).unwrap();
        assert!(perto(r.sustentada_mbps, 7.0) && perto(r.pico_mbps, 7.0));
    }

    #[test]
    fn janelas_iguais_dao_pico_igual_a_sustentada_sem_erro_de_arredondamento() {
        let r = resumir(&[j(1.0), j(333.3), j(333.3), j(333.3), j(333.3)], 1).unwrap();
        assert!(r.pico_mbps >= r.sustentada_mbps);
    }

    #[test]
    fn janela_mais_curta_conta_pelo_tempo_dela() {
        // 6,25 MB em 0,5 s = 100 Mbps; os segundos somados incluem a janela curta
        let curta = Janela { bytes: 6_250_000, segundos: 0.5 };
        let r = resumir(&[j(1.0), j(100.0), curta], 1).unwrap();
        assert!(perto(r.sustentada_mbps, 100.0));
        assert!(perto(r.segundos, 1.5));
    }

    #[test]
    fn sem_janela_depois_do_aquecimento_nao_inventa_numero() {
        assert_eq!(resumir(&[], 1), None);
        assert_eq!(resumir(&[j(500.0)], 1), None);
        assert_eq!(resumir(&[], 0), None);
    }

    #[test]
    fn janelas_de_duracao_invalida_sao_ignoradas() {
        let ruins = [
            Janela { bytes: 1000, segundos: 0.0 },
            Janela { bytes: 1000, segundos: f64::NAN },
            Janela { bytes: 1000, segundos: -1.0 },
        ];
        assert_eq!(resumir(&ruins, 0), None);
        let r = resumir(&[ruins[0], j(80.0)], 0).unwrap();
        assert_eq!(r.janelas, 1);
        assert!(perto(r.sustentada_mbps, 80.0));
    }

    #[test]
    fn janela_sem_bytes_conta_como_zero_mbps() {
        let r = resumir(&[j(1.0), Janela { bytes: 0, segundos: 1.0 }, j(100.0), j(100.0)], 1).unwrap();
        assert!(perto(r.sustentada_mbps, 100.0));
        assert_eq!(r.janelas, 3);
    }
}
