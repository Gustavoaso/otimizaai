//! Uso da CPU quando o `sysinfo` não entrega nada no Windows. O `sysinfo` 0.32.1 lê o uso dos
//! contadores PDH `\Processor(N)\% Idle Time`; se o Windows não aceita o contador, ele deixa o
//! uso em 0,0 para sempre (sem erro). Depois de 10 amostras zeradas o app passa a ler o uso
//! por WMI (`Win32_PerfFormattedData_PerfOS_Processor`). Tudo aqui é puro e testado em qualquer sistema.

pub const FONTE_SYSINFO: &str = "sysinfo";
pub const FONTE_WMI: &str = "wmi";

pub const AGUARDANDO_LEITURA: &str = "aguardando_leitura";
pub const CONTADOR_INDISPONIVEL: &str = "contador_cpu_indisponivel";

/// PREMISSA: 10 amostras de 1 s (10 s) com todos os núcleos em 0,0 indicam leitura quebrada, não CPU
/// ociosa (um núcleo ocioso real raramente marca 0,0 exato, e todos juntos por 10 s, nunca)
pub const AMOSTRAS_ZERADAS: u32 = 10;

/// Decide, a cada coleta, se vale o uso do WMI no lugar do `sysinfo`
#[derive(Debug, Default)]
pub struct DecisorAlternativa {
    zeradas: u32,
}

impl DecisorAlternativa {
    /// `uso_total` e `nucleos` são o que o `sysinfo` leu agora. Devolve `true` enquanto o WMI deve
    /// ser usado. Uma única leitura diferente de zero do `sysinfo` volta tudo ao normal
    pub fn observar(&mut self, uso_total: f32, nucleos: &[f32], habilitado: bool) -> bool {
        let tudo_zero = !nucleos.is_empty() && uso_total == 0.0 && nucleos.iter().all(|u| *u == 0.0);
        if habilitado && tudo_zero {
            self.zeradas = self.zeradas.saturating_add(1);
        } else {
            self.zeradas = 0;
        }
        self.zeradas >= AMOSTRAS_ZERADAS
    }
}

/// Uso lido por WMI: total e um valor por núcleo lógico, em ordem
#[derive(Debug, Clone, PartialEq)]
pub struct UsoWmi {
    pub total: f32,
    pub nucleos: Vec<f32>,
}

/// Linhas (`Name`, `PercentProcessorTime`) → uso. Os nomes são "0", "1"... e "_Total". Linha sem
/// valor é descartada (não vira 0). Sem nenhum núcleo, ou com buraco na numeração, é erro
pub fn interpretar(linhas: &[(String, Option<u64>)]) -> Result<UsoWmi, String> {
    // PREMISSA: até 64 processadores lógicos; acima disso o Windows usa grupos e os nomes viram "0,1" etc.,
    // que caem no erro de numeração incompleta (indisponível, nunca valor inventado)
    let mut total = None;
    let mut por_indice: Vec<(usize, f32)> = Vec::new();
    for (nome, valor) in linhas {
        let Some(valor) = valor else { continue };
        let pct = (*valor).min(100) as f32;
        if nome.eq_ignore_ascii_case("_Total") {
            total = Some(pct);
        } else if let Ok(indice) = nome.parse::<usize>() {
            por_indice.push((indice, pct));
        }
    }
    if por_indice.is_empty() {
        return Err("o WMI não devolveu o uso de nenhum núcleo".to_string());
    }
    por_indice.sort_by_key(|(indice, _)| *indice);
    if por_indice.iter().enumerate().any(|(posicao, (indice, _))| posicao != *indice) {
        return Err("o WMI devolveu a numeração dos núcleos incompleta".to_string());
    }
    let nucleos: Vec<f32> = por_indice.into_iter().map(|(_, pct)| pct).collect();
    let total = total.unwrap_or_else(|| nucleos.iter().sum::<f32>() / nucleos.len() as f32);
    Ok(UsoWmi { total, nucleos })
}

/// Uso que a métrica da CPU publica. `total` ausente = indisponível, com `motivo` (nunca 0 inventado)
#[derive(Debug, Clone, PartialEq)]
pub struct UsoCpu {
    pub total: Option<f32>,
    pub nucleos: Vec<f32>,
    pub fonte: &'static str,
    pub motivo: Option<&'static str>,
    pub detalhe: Option<String>,
}

/// `lido_pelo_sysinfo`: (total, núcleos). `wmi`: a última leitura da thread WMI (`None` = ainda não veio)
pub fn escolher(
    lido_pelo_sysinfo: (f32, Vec<f32>),
    usar_wmi: bool,
    wmi: Option<Result<UsoWmi, String>>,
) -> UsoCpu {
    if !usar_wmi {
        let (total, nucleos) = lido_pelo_sysinfo;
        return UsoCpu { total: Some(total), nucleos, fonte: FONTE_SYSINFO, motivo: None, detalhe: None };
    }
    let sem_uso = |motivo, detalhe| UsoCpu { total: None, nucleos: vec![], fonte: FONTE_WMI, motivo: Some(motivo), detalhe };
    match wmi {
        None => sem_uso(AGUARDANDO_LEITURA, None),
        Some(Err(erro)) => sem_uso(CONTADOR_INDISPONIVEL, Some(erro)),
        Some(Ok(uso)) => UsoCpu { total: Some(uso.total), nucleos: uso.nucleos, fonte: FONTE_WMI, motivo: None, detalhe: None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linha(nome: &str, valor: Option<u64>) -> (String, Option<u64>) {
        (nome.to_string(), valor)
    }

    #[test]
    fn so_cai_na_alternativa_apos_dez_amostras_zeradas_seguidas() {
        let mut d = DecisorAlternativa::default();
        let zeros = [0.0; 16];
        for _ in 0..9 {
            assert!(!d.observar(0.0, &zeros, true));
        }
        assert!(d.observar(0.0, &zeros, true));
        assert!(d.observar(0.0, &zeros, true));
    }

    #[test]
    fn uma_leitura_com_uso_zera_a_contagem_e_desliga_a_alternativa() {
        let mut d = DecisorAlternativa::default();
        for _ in 0..10 {
            d.observar(0.0, &[0.0, 0.0], true);
        }
        assert!(!d.observar(3.5, &[0.0, 7.0], true));
        // recomeça do zero: mais 9 não bastam
        for _ in 0..9 {
            assert!(!d.observar(0.0, &[0.0, 0.0], true));
        }
        assert!(d.observar(0.0, &[0.0, 0.0], true));
    }

    #[test]
    fn um_nucleo_com_uso_ja_basta_para_nao_ser_leitura_quebrada() {
        let mut d = DecisorAlternativa::default();
        for _ in 0..20 {
            assert!(!d.observar(0.0, &[0.0, 0.1, 0.0], true));
        }
    }

    #[test]
    fn sem_nucleos_ou_fora_do_windows_nunca_cai_na_alternativa() {
        let mut d = DecisorAlternativa::default();
        for _ in 0..20 {
            assert!(!d.observar(0.0, &[], true));
            assert!(!d.observar(0.0, &[0.0, 0.0], false));
        }
    }

    #[test]
    fn interpreta_total_e_nucleos_em_ordem() {
        let linhas = [linha("1", Some(20)), linha("_Total", Some(15)), linha("0", Some(10)), linha("10", Some(5))];
        // "10" sem "2".."9": numeração incompleta é erro, não um vetor torto
        assert!(interpretar(&linhas).is_err());

        let boas = [linha("1", Some(20)), linha("_Total", Some(15)), linha("0", Some(10))];
        assert_eq!(interpretar(&boas), Ok(UsoWmi { total: 15.0, nucleos: vec![10.0, 20.0] }));
    }

    #[test]
    fn sem_total_usa_a_media_e_limita_a_100() {
        let linhas = [linha("0", Some(40)), linha("1", Some(250))];
        assert_eq!(interpretar(&linhas), Ok(UsoWmi { total: 70.0, nucleos: vec![40.0, 100.0] }));
    }

    #[test]
    fn valor_nulo_e_descartado_e_sem_nucleos_e_erro() {
        let linhas = [linha("0", None), linha("_Total", Some(5))];
        assert!(interpretar(&linhas).is_err());
        assert!(interpretar(&[]).is_err());
        assert!(interpretar(&[linha("nome estranho", Some(1))]).is_err());
        // um núcleo nulo cria buraco na numeração: erro, nunca 0 inventado
        assert!(interpretar(&[linha("0", Some(1)), linha("1", None), linha("2", Some(3))]).is_err());
    }

    #[test]
    fn escolher_usa_o_sysinfo_enquanto_nao_cai_na_alternativa() {
        let uso = escolher((12.0, vec![10.0, 14.0]), false, None);
        assert_eq!((uso.total, uso.fonte, uso.motivo), (Some(12.0), FONTE_SYSINFO, None));
        assert_eq!(uso.nucleos, vec![10.0, 14.0]);
    }

    #[test]
    fn escolher_na_alternativa_publica_wmi_aguardando_ou_erro_sem_zero() {
        let aguardando = escolher((0.0, vec![0.0]), true, None);
        assert_eq!((aguardando.total, aguardando.motivo, aguardando.fonte), (None, Some(AGUARDANDO_LEITURA), FONTE_WMI));

        let erro = escolher((0.0, vec![0.0]), true, Some(Err("HRESULT 0x80041010".into())));
        assert_eq!((erro.total, erro.motivo), (None, Some(CONTADOR_INDISPONIVEL)));
        assert_eq!(erro.detalhe.as_deref(), Some("HRESULT 0x80041010"));
        assert!(erro.nucleos.is_empty());

        let boa = escolher((0.0, vec![0.0]), true, Some(Ok(UsoWmi { total: 8.0, nucleos: vec![7.0, 9.0] })));
        assert_eq!((boa.total, boa.fonte, boa.motivo, boa.detalhe), (Some(8.0), FONTE_WMI, None, None));
        assert_eq!(boa.nucleos, vec![7.0, 9.0]);
    }
}
