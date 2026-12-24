use super::cpu_alternativa::{self, DecisorAlternativa, UsoWmi};
use super::sensor::{self, Sensor};
use super::wmi_leitor;
use serde::{Deserialize, Serialize};
use sysinfo::{Components, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaCpu {
    pub uso_total: Option<f32>,     // 0.0–100.0; None = sem leitura (ver uso_motivo), nunca 0 inventado (RN14b)
    pub uso_por_nucleo: Vec<f32>,   // um por núcleo lógico; vazio sem leitura
    pub uso_motivo: Option<String>, // por que o uso está None (ver cpu_alternativa.rs)
    pub uso_detalhe_tecnico: Option<String>, // erro técnico do sistema, para a tela e o suporte
    pub uso_fonte: String,          // "sysinfo" ou "wmi" (alternativa, ver cpu_alternativa.rs)
    pub frequencia_mhz: u64,
    pub temperatura_c: Option<f32>, // None se o SO não expor
    pub temperatura_motivo: Option<String>, // por que está None (ver sensor.rs)
    pub num_nucleos_fisicos: usize,
    pub num_nucleos_logicos: usize,
}

/// O que a coleta de CPU pede ao sistema
pub trait FonteCpu {
    fn atualizar(&mut self);
    fn uso_total(&self) -> f32;
    /// (uso em %, frequência em MHz) de cada núcleo lógico
    fn nucleos(&self) -> Vec<(f32, u64)>;
    fn nucleos_fisicos(&self) -> Option<usize>;
}

impl FonteCpu for System {
    fn atualizar(&mut self) {
        self.refresh_cpu_all();
    }

    fn uso_total(&self) -> f32 {
        self.global_cpu_usage()
    }

    fn nucleos(&self) -> Vec<(f32, u64)> {
        self.cpus().iter().map(|c| (c.cpu_usage(), c.frequency())).collect()
    }

    fn nucleos_fisicos(&self) -> Option<usize> {
        self.physical_core_count()
    }
}

/// Guarda entre as coletas a contagem de amostras zeradas (ver `cpu_alternativa`)
#[derive(Default)]
pub struct EstadoCpu {
    decisor: DecisorAlternativa,
}

/// Liga/desliga a consulta WMI da CPU e devolve a última leitura dela
fn consultar_wmi(pedir: bool) -> Option<Result<UsoWmi, String>> {
    wmi_leitor::pedir_cpu(pedir);
    if !pedir {
        return None;
    }
    // Primeiro o contador de tempo do kernel (não depende dos contadores PDH/WMI, que podem estar
    // corrompidos); o WMI só entra se o kernel não entregar
    // (a 1ª chamada só guarda a base e cai no WMI por 1 s)
    if let Ok(uso) = super::cpu_nt::ler() {
        return Some(Ok(uso));
    }
    wmi_leitor::iniciar();
    wmi_leitor::cpu()
}

pub fn coletar(sys: &mut System, components: &mut Components, estado: &mut EstadoCpu) -> MetricaCpu {
    // Busca sensor com nome relacionado à CPU — suporte varia por SO e hardware
    let mut metrica = ler(sys, components.iter_mut(), estado, cfg!(windows), consultar_wmi);
    // Com a leitura de sensores ativa (RN30), o auxiliar é a fonte primária da temperatura; a coleta só lê o guardado
    aplicar_auxiliar(&mut metrica, super::sensores_helper::temperatura_cpu());
    metrica
}

/// `None` = auxiliar inativo, vale o que o sistema deu. Ativo: o valor dele manda; sem valor, o motivo dele
/// (o do sistema, "o Windows não expõe", seria falso com o driver carregado)
fn aplicar_auxiliar(metrica: &mut MetricaCpu, auxiliar: Option<Result<f32, &'static str>>) {
    match auxiliar {
        None => {}
        Some(Ok(graus)) => {
            metrica.temperatura_c = Some(graus);
            metrica.temperatura_motivo = None;
        }
        Some(Err(motivo)) => {
            if metrica.temperatura_c.is_none() {
                metrica.temperatura_motivo = Some(motivo.to_string());
            }
        }
    }
}

fn ler<'a, S: Sensor + 'a>(
    fonte: &mut impl FonteCpu,
    sensores: impl IntoIterator<Item = &'a mut S>,
    estado: &mut EstadoCpu,
    alternativa_habilitada: bool,
    wmi: impl FnOnce(bool) -> Option<Result<UsoWmi, String>>,
) -> MetricaCpu {
    fonte.atualizar();
    let nucleos = fonte.nucleos();
    let uso_sysinfo: Vec<f32> = nucleos.iter().map(|(uso, _)| *uso).collect();
    let usar_wmi = estado.decisor.observar(fonte.uso_total(), &uso_sysinfo, alternativa_habilitada);
    let uso = cpu_alternativa::escolher((fonte.uso_total(), uso_sysinfo), usar_wmi, wmi(usar_wmi));

    let (temperatura_c, motivo) = sensor::temperatura(sensores, &["cpu", "package", "tdie"], cfg!(windows));
    MetricaCpu {
        uso_total: uso.total,
        uso_por_nucleo: uso.nucleos,
        uso_motivo: uso.motivo.map(String::from),
        uso_detalhe_tecnico: uso.detalhe,
        uso_fonte: uso.fonte.to_string(),
        frequencia_mhz: nucleos.first().map(|(_, mhz)| *mhz).unwrap_or(0),
        temperatura_c,
        temperatura_motivo: motivo.map(String::from),
        num_nucleos_fisicos: fonte.nucleos_fisicos().unwrap_or(0),
        num_nucleos_logicos: nucleos.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coleta::sensor::falso::SensorFalso;

    // Só publica os valores depois de atualizada, como o sysinfo
    #[derive(Default)]
    struct CpuFalsa {
        atualizada: bool,
        nucleos: Vec<(f32, u64)>,
        fisicos: Option<usize>,
    }

    impl FonteCpu for CpuFalsa {
        fn atualizar(&mut self) {
            self.atualizada = true;
        }

        fn uso_total(&self) -> f32 {
            // média dos núcleos, como o total do sistema
            if self.atualizada && !self.nucleos.is_empty() {
                self.nucleos.iter().map(|(uso, _)| uso).sum::<f32>() / self.nucleos.len() as f32
            } else {
                0.0
            }
        }

        fn nucleos(&self) -> Vec<(f32, u64)> {
            if self.atualizada { self.nucleos.clone() } else { vec![] }
        }

        fn nucleos_fisicos(&self) -> Option<usize> {
            self.fisicos
        }
    }

    fn cpu_falsa() -> CpuFalsa {
        CpuFalsa { nucleos: vec![(40.0, 3600), (44.0, 2400)], fisicos: Some(1), ..Default::default() }
    }

    fn ler_sem_alternativa<'a>(fonte: &mut CpuFalsa, sensores: impl IntoIterator<Item = &'a mut SensorFalso>) -> MetricaCpu {
        ler(fonte, sensores, &mut EstadoCpu::default(), false, |_| None)
    }

    fn temperatura_de(sensores: &mut [SensorFalso]) -> Option<f32> {
        ler_sem_alternativa(&mut cpu_falsa(), sensores).temperatura_c
    }

    #[test]
    fn converte_a_leitura_do_sistema() {
        let m = ler_sem_alternativa(&mut cpu_falsa(), &mut [SensorFalso::new("CPU die", 65.0)]);

        assert_eq!(m.uso_total, Some(42.0));
        assert_eq!((m.uso_fonte.as_str(), m.uso_motivo), ("sysinfo", None));
        assert_eq!(m.uso_por_nucleo, vec![40.0, 44.0]);
        assert_eq!(m.frequencia_mhz, 3600);
        assert_eq!(m.temperatura_c, Some(65.0));
        assert_eq!(m.num_nucleos_fisicos, 1);
        assert_eq!(m.num_nucleos_logicos, 2);
    }

    #[test]
    fn sistema_sem_dados_vira_zero() {
        let m = ler_sem_alternativa(&mut CpuFalsa::default(), &mut Vec::<SensorFalso>::new());

        assert!(m.uso_por_nucleo.is_empty());
        assert_eq!(m.frequencia_mhz, 0);
        assert_eq!(m.num_nucleos_fisicos, 0);
        assert_eq!(m.num_nucleos_logicos, 0);
        assert_eq!(m.temperatura_c, None);
    }

    fn metrica_sem_temperatura() -> MetricaCpu {
        let mut sensores = [SensorFalso::new("Computer", 40.0)];
        let mut fonte = CpuFalsa { nucleos: vec![(10.0, 3000)], fisicos: Some(1), ..Default::default() };
        ler(&mut fonte, &mut sensores, &mut EstadoCpu::default(), false, |_| None)
    }

    #[test]
    fn auxiliar_ativo_vira_a_fonte_primaria_e_inativo_nao_muda_nada() {
        let mut m = metrica_sem_temperatura();
        let motivo = m.temperatura_motivo.clone();
        aplicar_auxiliar(&mut m, None);
        assert_eq!((m.temperatura_c, m.temperatura_motivo.clone()), (None, motivo));
        aplicar_auxiliar(&mut m, Some(Ok(66.0)));
        assert_eq!((m.temperatura_c, m.temperatura_motivo), (Some(66.0), None));
    }

    #[test]
    fn auxiliar_ativo_sem_valor_troca_o_motivo_so_se_nao_ha_temperatura() {
        let mut m = metrica_sem_temperatura();
        aplicar_auxiliar(&mut m, Some(Err("leitura_velha")));
        assert_eq!((m.temperatura_c, m.temperatura_motivo.as_deref()), (None, Some("leitura_velha")));
        m.temperatura_c = Some(50.0);
        aplicar_auxiliar(&mut m, Some(Err("leitura_velha")));
        assert_eq!(m.temperatura_c, Some(50.0));
    }

    #[test]
    fn reconhece_os_nomes_de_sensor_de_cpu_e_le_so_o_escolhido() {
        for rotulo in ["CPU die", "Package id 0", "k10temp Tdie"] {
            let mut sensores = [
                SensorFalso::new("nvme", 30.0),
                SensorFalso::new(rotulo, 71.0),
                SensorFalso::new("cpu 2", 90.0),
            ];

            assert_eq!(temperatura_de(&mut sensores), Some(71.0), "{rotulo}");
            assert_eq!(sensores.map(|s| s.leituras), [0, 1, 0]);
        }
    }

    #[test]
    fn sem_sensor_de_cpu_nao_ha_temperatura() {
        assert_eq!(temperatura_de(&mut [SensorFalso::new("nvme", 30.0)]), None);
    }

    // No Windows o sysinfo só devolve "Computer": sem leitura, mas com motivo para a tela
    #[test]
    fn sensor_computer_do_windows_fica_sem_leitura_com_motivo() {
        let m = ler_sem_alternativa(&mut cpu_falsa(), &mut [SensorFalso::new("Computer", 40.0)]);

        assert_eq!(m.temperatura_c, None);
        let esperado = if cfg!(windows) { "sem_sensor_no_windows" } else { "sem_sensor" };
        assert_eq!(m.temperatura_motivo.as_deref(), Some(esperado));
        assert_eq!(ler_sem_alternativa(&mut cpu_falsa(), &mut [SensorFalso::new("CPU die", 65.0)]).temperatura_motivo, None);
    }

    #[test]
    fn falha_de_leitura_do_sensor_nao_vira_temperatura() {
        for valor in [f32::NAN, f32::INFINITY] {
            assert_eq!(temperatura_de(&mut [SensorFalso::new("cpu", valor)]), None);
        }
    }

    // Reprodução do defeito do Windows do dono: o sysinfo entrega 0,0 em todos os núcleos para sempre
    fn cpu_zerada() -> CpuFalsa {
        CpuFalsa { nucleos: vec![(0.0, 3001); 16], fisicos: Some(8), ..Default::default() }
    }

    fn coletar_n_vezes(n: usize, wmi: Option<Result<UsoWmi, String>>) -> (MetricaCpu, Vec<bool>) {
        let mut fonte = cpu_zerada();
        let mut estado = EstadoCpu::default();
        let mut pedidos = vec![];
        let mut ultima = None;
        for _ in 0..n {
            let mut sensores: Vec<SensorFalso> = vec![];
            ultima = Some(ler(&mut fonte, &mut sensores, &mut estado, true, |pedir| {
                pedidos.push(pedir);
                if pedir { wmi.clone() } else { None }
            }));
        }
        (ultima.unwrap(), pedidos)
    }

    #[test]
    fn zero_por_dez_amostras_so_pede_o_wmi_na_decima() {
        let (m, pedidos) = coletar_n_vezes(9, None);
        assert_eq!(m.uso_total, Some(0.0));
        assert_eq!(m.uso_fonte, "sysinfo");
        assert!(pedidos.iter().all(|p| !p));

        let (m, pedidos) = coletar_n_vezes(10, None);
        assert_eq!((m.uso_total, m.uso_fonte.as_str(), m.uso_motivo.as_deref()), (None, "wmi", Some("aguardando_leitura")));
        assert_eq!(pedidos.iter().filter(|p| **p).count(), 1);
    }

    #[test]
    fn com_a_leitura_do_wmi_publica_o_uso_e_a_origem() {
        let wmi = UsoWmi { total: 9.0, nucleos: vec![8.0; 16] };
        let (m, _) = coletar_n_vezes(10, Some(Ok(wmi)));
        assert_eq!((m.uso_total, m.uso_fonte.as_str(), m.uso_motivo), (Some(9.0), "wmi", None));
        assert_eq!(m.uso_por_nucleo, vec![8.0; 16]);
        assert_eq!(m.num_nucleos_logicos, 16);
        assert_eq!(m.frequencia_mhz, 3001);
    }

    #[test]
    fn se_o_wmi_tambem_falha_fica_indisponivel_com_detalhe_e_nunca_zero() {
        let (m, _) = coletar_n_vezes(12, Some(Err("consulta Processor: HRESULT Call failed with: 0x80041010".into())));
        assert_eq!(m.uso_total, None);
        assert!(m.uso_por_nucleo.is_empty());
        assert_eq!(m.uso_motivo.as_deref(), Some("contador_cpu_indisponivel"));
        assert_eq!(m.uso_detalhe_tecnico.as_deref(), Some("consulta Processor: HRESULT Call failed with: 0x80041010"));
    }

    #[test]
    fn fora_do_windows_zero_continua_sendo_a_leitura_do_sistema() {
        let mut fonte = cpu_zerada();
        let mut estado = EstadoCpu::default();
        let mut m = None;
        for _ in 0..30 {
            m = Some(ler(&mut fonte, Vec::<SensorFalso>::new().iter_mut(), &mut estado, false, |pedir| {
                assert!(!pedir, "fora do Windows nunca consulta o WMI");
                None
            }));
        }
        assert_eq!(m.unwrap().uso_total, Some(0.0));
    }
}
