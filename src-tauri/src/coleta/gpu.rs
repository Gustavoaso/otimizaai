use super::adlx_leitor;
use super::gpu_uso;
use super::nvml_leitor::{self, Leitura};
use super::sensor::{self, Sensor};
use serde::{Deserialize, Serialize};
use sysinfo::Components;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaGpu {
    pub uso_pct: Option<f32>,        // 0–100, None se não disponível
    pub uso_motivo: Option<String>,  // por que o uso está None (ver gpu_uso.rs)
    pub uso_detalhe_tecnico: Option<String>, // erro técnico do sistema, para a tela e o suporte
    pub temperatura_c: Option<f32>,
    pub temperatura_motivo: Option<String>, // por que a temperatura está None (ver sensor.rs)
    pub vram_usada_mb: Option<u64>,
    pub vram_total_mb: Option<u64>,
    pub nome: Option<String>,
}

pub fn coletar(components: &mut Components) -> MetricaGpu {
    // `sysinfo` não expõe uso nem nome: no macOS vêm do IOKit; no Windows, o uso vem do contador
    // GPUEngine (WMI, com cache); no Linux, nada
    #[cfg(target_os = "macos")]
    let (uso_pct, nome, uso_motivo, uso_detalhe) = {
        let leitura = super::gpu_macos::ler();
        (leitura.uso_pct, leitura.nome, None, None)
    };
    #[cfg(not(target_os = "macos"))]
    let (uso_pct, nome, uso_motivo, uso_detalhe) = {
        let leitura = gpu_uso::ler();
        (leitura.uso_pct, None, leitura.motivo, leitura.detalhe)
    };

    let mut metrica = montar(components.iter_mut(), uso_pct, nome, uso_motivo);
    metrica.uso_detalhe_tecnico = uso_detalhe;
    // No Windows a NVML (placa NVIDIA) é a fonte primária; sem ela a leitura acima segue (RN14f)
    let nvml = nvml_leitor::ler();
    let nvml_entregou = matches!(nvml, Some(Leitura::Dados(_)));
    aplicar_nvml(&mut metrica, nvml);
    // Sem dados da NVML, a ADLX (placa AMD) vale como fonte; com os dois, a NVML manda (RN14f, D-078)
    if !nvml_entregou {
        aplicar_adlx(&mut metrica, adlx_leitor::ler());
        if metrica.nome.is_none() {
            metrica.nome = adlx_leitor::nome_alternativo();
        }
    }
    // Reserva (RN30): só se NVML, ADLX e o sistema não deram temperatura e a leitura de sensores está ativa
    aplicar_auxiliar(&mut metrica, super::sensores_helper::temperatura_gpu());
    metrica
}

/// O auxiliar de sensores só preenche a temperatura que as outras fontes deixaram vazia; sem valor dele
/// (ou inativo) nada muda, para não trocar o motivo que a NVML/ADLX já explicou
fn aplicar_auxiliar(metrica: &mut MetricaGpu, auxiliar: Option<Result<f32, &'static str>>) {
    if let (None, Some(Ok(graus))) = (metrica.temperatura_c, auxiliar) {
        metrica.temperatura_c = Some(graus);
        metrica.temperatura_motivo = None;
    }
}

/// Mesma regra da NVML para a ADLX, com uma diferença: placa AMD ausente (`sem_amd`) não mexe em nada, porque
/// o motivo da temperatura já veio da NVML. Já "aguardando" e "velha" da ADLX valem, para a tela não dizer
/// "sem NVIDIA" a quem tem AMD e ainda está esperando a primeira leitura
fn aplicar_adlx(metrica: &mut MetricaGpu, leitura: Option<Leitura>) {
    match leitura {
        Some(Leitura::Sem { motivo, .. }) if motivo == adlx_leitor::SEM_AMD => {}
        outra => aplicar_nvml(metrica, outra),
    }
}

/// Sobrepõe a leitura da NVML à base (WMI para o uso, sensor para a temperatura). Campo que a NVML
/// não entregou mantém o valor da base; sem NVML a temperatura ganha o motivo da ausência
fn aplicar_nvml(metrica: &mut MetricaGpu, leitura: Option<Leitura>) {
    match leitura {
        None => {}
        Some(Leitura::Sem { motivo, .. }) => {
            if metrica.temperatura_c.is_none() {
                metrica.temperatura_motivo = Some(motivo.to_string());
            }
        }
        Some(Leitura::Dados(d)) => {
            if d.nome.is_some() {
                metrica.nome = d.nome;
            }
            if d.uso_pct.is_some() {
                metrica.uso_pct = d.uso_pct;
                metrica.uso_motivo = None;
                metrica.uso_detalhe_tecnico = None;
            }
            match d.temperatura_c {
                Some(_) => {
                    metrica.temperatura_c = d.temperatura_c;
                    metrica.temperatura_motivo = None;
                }
                // A NVML respondeu, mas sem temperatura: o motivo é de leitura sem valor válido
                None if metrica.temperatura_c.is_none() => {
                    metrica.temperatura_motivo = Some(sensor::LEITURA_INVALIDA.to_string());
                }
                None => {}
            }
            if d.vram_total_mb.is_some() {
                metrica.vram_usada_mb = d.vram_usada_mb;
                metrica.vram_total_mb = d.vram_total_mb;
            }
        }
    }
}

/// Junta a leitura do sistema (uso e nome) com a do sensor de temperatura
fn montar<'a, S: Sensor + 'a>(
    sensores: impl IntoIterator<Item = &'a mut S>,
    uso_pct: Option<f32>,
    nome: Option<String>,
    uso_motivo: Option<&'static str>,
) -> MetricaGpu {
    let (temperatura_c, motivo) = sensor::temperatura(sensores, &["gpu", "video", "display"], cfg!(windows));
    // VRAM fica None: memória unificada não é VRAM, e não há leitura confiável
    MetricaGpu {
        uso_pct,
        uso_motivo: uso_motivo.map(String::from),
        uso_detalhe_tecnico: None,
        temperatura_c,
        temperatura_motivo: motivo.map(String::from),
        vram_usada_mb: None,
        vram_total_mb: None,
        nome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coleta::sensor::falso::SensorFalso;

    // Todo Mac Apple Silicon publica o IOAccelerator: aqui a ausência é defeito
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn coletar_le_uso_e_nome_reais_no_apple_silicon() {
        let m = coletar(&mut Components::new());

        let uso = m.uso_pct.expect("uso da GPU não lido");
        assert!((0.0..=100.0).contains(&uso), "uso fora da faixa: {uso}");
        assert!(m.nome.expect("nome da GPU não lido").starts_with("Apple"));
        // Memória unificada não é VRAM
        assert_eq!(m.vram_usada_mb, None);
        assert_eq!(m.vram_total_mb, None);
    }

    fn base() -> MetricaGpu {
        montar(&mut [SensorFalso::new("cpu", 50.0)], Some(9.0), None, None)
    }

    fn dados() -> crate::coleta::nvml_leitor::DadosNvml {
        crate::coleta::nvml_leitor::DadosNvml {
            nome: Some("NVIDIA GeForce RTX 3060".into()),
            temperatura_c: Some(66.0),
            uso_pct: Some(31.0),
            vram_usada_mb: Some(1024),
            vram_total_mb: Some(12288),
        }
    }

    #[test]
    fn nvml_vira_a_fonte_primaria_de_tudo() {
        let mut m = base();
        m.uso_motivo = Some("contador_indisponivel".into());
        m.uso_detalhe_tecnico = Some("erro".into());
        aplicar_nvml(&mut m, Some(Leitura::Dados(dados())));

        assert_eq!((m.uso_pct, m.temperatura_c, m.temperatura_motivo), (Some(31.0), Some(66.0), None));
        assert_eq!((m.uso_motivo, m.uso_detalhe_tecnico), (None, None));
        assert_eq!((m.vram_usada_mb, m.vram_total_mb), (Some(1024), Some(12288)));
        assert_eq!(m.nome.as_deref(), Some("NVIDIA GeForce RTX 3060"));
    }

    #[test]
    fn campo_ausente_na_nvml_mantem_a_leitura_de_reserva() {
        let mut m = base();
        let d = crate::coleta::nvml_leitor::DadosNvml { uso_pct: None, temperatura_c: None, ..dados() };
        aplicar_nvml(&mut m, Some(Leitura::Dados(d)));

        assert_eq!(m.uso_pct, Some(9.0));
        assert_eq!(m.temperatura_c, None);
        assert_eq!(m.temperatura_motivo.as_deref(), Some("leitura_invalida"));
    }

    #[test]
    fn sem_nvidia_so_explica_a_temperatura_e_nao_mexe_no_resto() {
        for (motivo, esperado) in [("sem_nvidia", "sem_nvidia"), ("aguardando_leitura", "aguardando_leitura"), ("leitura_velha", "leitura_velha")] {
            let mut m = base();
            aplicar_nvml(&mut m, Some(Leitura::Sem { motivo, detalhe: Some("x".into()) }));
            assert_eq!(m.temperatura_motivo.as_deref(), Some(esperado));
            assert_eq!((m.uso_pct, m.temperatura_c, m.vram_total_mb, m.nome.clone()), (Some(9.0), None, None, None));
        }
    }

    #[test]
    fn adlx_entra_como_a_nvml_e_so_o_sem_amd_nao_explica_nada() {
        let mut m = base();
        aplicar_adlx(&mut m, Some(Leitura::Dados(dados())));
        assert_eq!((m.uso_pct, m.temperatura_c, m.vram_total_mb), (Some(31.0), Some(66.0), Some(12288)));

        // sem placa AMD: o motivo que a NVML deixou continua
        let mut m = base();
        m.temperatura_motivo = Some("sem_nvidia".into());
        aplicar_adlx(&mut m, Some(Leitura::Sem { motivo: "sem_amd", detalhe: Some("x".into()) }));
        assert_eq!(m.temperatura_motivo.as_deref(), Some("sem_nvidia"));

        // AMD ainda lendo pela primeira vez: a tela diz que está lendo, não "sem NVIDIA"
        aplicar_adlx(&mut m, Some(Leitura::Sem { motivo: "aguardando_leitura", detalhe: None }));
        assert_eq!(m.temperatura_motivo.as_deref(), Some("aguardando_leitura"));

        // fora do Windows (None) nada muda
        let antes = m.temperatura_motivo.clone();
        aplicar_adlx(&mut m, None);
        assert_eq!(m.temperatura_motivo, antes);
    }

    #[test]
    fn fora_do_windows_a_nvml_nao_altera_nada() {
        let mut m = base();
        let antes = m.temperatura_motivo.clone();
        aplicar_nvml(&mut m, None);
        assert_eq!(m.temperatura_motivo, antes);
    }

    #[test]
    fn auxiliar_e_so_reserva_da_gpu() {
        let mut vazia = montar(&mut [SensorFalso::new("Computer", 1.0)], None, None, None);
        vazia.temperatura_motivo = Some("sem_nvidia".into());
        aplicar_auxiliar(&mut vazia, None);
        aplicar_auxiliar(&mut vazia, Some(Err("sem_sensor")));
        assert_eq!((vazia.temperatura_c, vazia.temperatura_motivo.as_deref()), (None, Some("sem_nvidia")));
        aplicar_auxiliar(&mut vazia, Some(Ok(58.0)));
        assert_eq!((vazia.temperatura_c, vazia.temperatura_motivo), (Some(58.0), None));
        let mut da_nvml = montar(&mut [SensorFalso::new("gpu", 66.0)], None, None, None);
        aplicar_auxiliar(&mut da_nvml, Some(Ok(58.0)));
        assert_eq!(da_nvml.temperatura_c, Some(66.0));
    }

    fn temperatura_de(sensores: &mut [SensorFalso]) -> Option<f32> {
        montar(sensores, None, None, None).temperatura_c
    }

    #[test]
    fn monta_a_metrica_com_a_leitura_e_o_sensor() {
        let m = montar(&mut [SensorFalso::new("GPU die", 72.0)], Some(58.0), Some("GPU Exemplo".into()), None);

        assert_eq!(m.uso_pct, Some(58.0));
        assert_eq!(m.nome.as_deref(), Some("GPU Exemplo"));
        assert_eq!(m.temperatura_c, Some(72.0));
        assert_eq!((m.vram_usada_mb, m.vram_total_mb), (None, None));
    }

    #[test]
    fn reconhece_os_nomes_de_sensor_de_gpu() {
        for rotulo in ["amdgpu edge", "Video", "Display"] {
            let mut sensores = [SensorFalso::new("cpu", 50.0), SensorFalso::new(rotulo, 61.0)];

            assert_eq!(temperatura_de(&mut sensores), Some(61.0), "{rotulo}");
            assert_eq!(sensores.map(|s| s.leituras), [0, 1]);
        }
    }

    #[test]
    fn sem_sensor_ou_sem_leitura_do_sistema_tudo_fica_ausente() {
        let m = montar(&mut [SensorFalso::new("cpu", 50.0)], None, None, Some("sem_dados"));

        assert_eq!((m.uso_pct, m.nome, m.temperatura_c), (None, None, None));
        // O motivo de cada leitura ausente segue junto, para a tela explicar
        assert_eq!(m.uso_motivo.as_deref(), Some("sem_dados"));
        let esperado = if cfg!(windows) { "sem_sensor_no_windows" } else { "sem_sensor" };
        assert_eq!(m.temperatura_motivo.as_deref(), Some(esperado));
    }

    // Rótulo real do sysinfo no Windows: "Computer" não casa com nenhum termo de GPU
    #[test]
    fn sensor_computer_do_windows_nao_vira_temperatura_da_gpu() {
        let m = montar(&mut [SensorFalso::new("Computer", 45.0)], None, None, None);

        assert_eq!(m.temperatura_c, None);
        assert!(m.temperatura_motivo.is_some());
    }

    #[test]
    fn falha_de_leitura_do_sensor_nao_vira_temperatura() {
        assert_eq!(temperatura_de(&mut [SensorFalso::new("gpu", f32::NAN)]), None);
    }
}
