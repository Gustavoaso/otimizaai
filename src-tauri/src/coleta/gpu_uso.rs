//! Uso da GPU no Windows pelo contador `GPUEngine` (o mesmo do Gerenciador de Tarefas), via WMI.
//! A consulta roda na thread de `wmi_leitor`; aqui ficam a agregação das linhas (pura e testada em
//! qualquer sistema) e a leitura do último resultado.

#[cfg(windows)]
use super::wmi_leitor;
use std::collections::HashMap;

pub const CONTADOR_INDISPONIVEL: &str = "contador_indisponivel";
pub const SEM_DADOS: &str = "sem_dados";
pub const SEM_LEITURA_NO_SISTEMA: &str = "sem_leitura_neste_sistema";
/// A thread WMI parou de atualizar (travou ou morreu): a última leitura não vale mais
pub const LEITURA_VELHA: &str = "leitura_velha";
pub const AGUARDANDO_LEITURA: &str = "aguardando_leitura";

/// Uma linha do contador: `Name` (ex. "pid_4321_luid_0x00000000_0x0000A1B2_phys_0_eng_3_engtype_3D")
/// e `UtilizationPercentage`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaEngine {
    pub nome: String,
    pub utilizacao: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeituraUso {
    pub uso_pct: Option<f32>,
    pub motivo: Option<&'static str>,
    /// Texto técnico do erro do sistema (HRESULT, mensagem), para a tela e o log
    pub detalhe: Option<String>,
}

/// (adaptador, número do engine, tipo do engine em minúsculo) a partir do `Name`; `None` se o nome
/// não tem o formato esperado. O Windows grava o tipo ora como "3D", ora como "3d"
fn separar_nome(nome: &str) -> Option<(String, String, String)> {
    let inicio = nome.find("luid_")?;
    let fim = nome.find("_eng_")?;
    let pos_tipo = nome.find("_engtype_")?;
    let tipo = &nome[pos_tipo + "_engtype_".len()..];
    let engine = nome.get(fim + "_eng_".len()..pos_tipo)?;
    (fim > inicio && !tipo.is_empty() && !engine.is_empty())
        .then(|| (nome[inicio..fim].to_lowercase(), engine.to_string(), tipo.to_lowercase()))
}

/// Como o Gerenciador de Tarefas: soma os processos de cada engine (adaptador + número + tipo) e
/// vale o engine mais ocupado, no máximo 100. Engines diferentes (`eng_0`, `eng_1`) nunca se somam:
/// são unidades de hardware distintas. Com mais de um adaptador vale o mais ocupado
/// (PREMISSA: o app mostra uma GPU só e o contador não diz qual é a principal)
pub fn agregar(linhas: &[LinhaEngine]) -> Option<f32> {
    let mut somas: HashMap<(String, String, String), u64> = HashMap::new();
    for l in linhas {
        if let Some(chave) = separar_nome(&l.nome) {
            *somas.entry(chave).or_default() += l.utilizacao;
        }
    }
    somas.into_values().max().map(|m| m.min(100) as f32)
}

/// Linhas cruas do WMI (`Name`, `UtilizationPercentage`) → linhas válidas. Valor nulo não é zero:
/// a linha é descartada, assim como a que veio sem nome
#[cfg_attr(not(windows), allow(dead_code))]
pub fn linhas_validas(cruas: Vec<(Option<String>, Option<u64>)>) -> Vec<LinhaEngine> {
    cruas.into_iter().filter_map(|(nome, utilizacao)| Some(LinhaEngine { nome: nome?, utilizacao: utilizacao? })).collect()
}

pub fn interpretar(lida: Result<Vec<LinhaEngine>, String>) -> LeituraUso {
    match lida {
        Err(erro) => LeituraUso { uso_pct: None, motivo: Some(CONTADOR_INDISPONIVEL), detalhe: Some(erro) },
        Ok(linhas) => match agregar(&linhas) {
            Some(uso) => LeituraUso { uso_pct: Some(uso), motivo: None, detalhe: None },
            None => LeituraUso { uso_pct: None, motivo: Some(SEM_DADOS), detalhe: None },
        },
    }
}

/// Último resultado da thread WMI; nos primeiros instantes ela ainda não respondeu
#[cfg(windows)]
pub fn ler() -> LeituraUso {
    wmi_leitor::iniciar();
    wmi_leitor::gpu().unwrap_or(LeituraUso { uso_pct: None, motivo: Some(AGUARDANDO_LEITURA), detalhe: None })
}

#[cfg(not(windows))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn ler() -> LeituraUso {
    LeituraUso { uso_pct: None, motivo: Some(SEM_LEITURA_NO_SISTEMA), detalhe: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linha(nome: &str, utilizacao: u64) -> LinhaEngine {
        LinhaEngine { nome: nome.into(), utilizacao }
    }

    const A: &str = "luid_0x00000000_0x0000A1B2_phys_0";
    const B: &str = "luid_0x00000000_0x0000C3D4_phys_0";

    fn nome(pid: u32, adaptador: &str, eng: u32, tipo: &str) -> String {
        format!("pid_{pid}_{adaptador}_eng_{eng}_engtype_{tipo}")
    }

    #[test]
    fn soma_os_processos_do_mesmo_engine_e_vale_o_engine_mais_ocupado() {
        let linhas = [
            linha(&nome(100, A, 0, "3D"), 30),
            linha(&nome(200, A, 0, "3D"), 25),
            linha(&nome(200, A, 5, "Copy"), 10),
            linha(&nome(300, A, 3, "VideoDecode"), 40),
        ];
        // engine 3D (eng_0) = 55 vence VideoDecode = 40 e Copy = 10
        assert_eq!(agregar(&linhas), Some(55.0));
    }

    #[test]
    fn engines_do_mesmo_tipo_com_numeros_diferentes_nao_se_somam() {
        let linhas = [linha(&nome(1, A, 0, "3D"), 20), linha(&nome(1, A, 1, "3D"), 15)];
        // eng_0 = 20 e eng_1 = 15 são unidades distintas: vale 20, não 35
        assert_eq!(agregar(&linhas), Some(20.0));
        let com_processos = [
            linha(&nome(1, A, 0, "3D"), 20),
            linha(&nome(2, A, 0, "3D"), 5),
            linha(&nome(1, A, 1, "3D"), 22),
        ];
        assert_eq!(agregar(&com_processos), Some(25.0));
    }

    #[test]
    fn tipo_em_maiusculo_e_minusculo_e_o_mesmo_engine() {
        // Instâncias reais de um Windows pt-BR vêm com "engtype_3d"
        let linhas = [linha(&nome(1, A, 0, "3D"), 30), linha(&nome(2, A, 0, "3d"), 20)];
        assert_eq!(agregar(&linhas), Some(50.0));
        let real = "pid_10128_luid_0x00000000_0x0000e2e8_phys_0_eng_0_engtype_3d";
        assert_eq!(agregar(&[linha(real, 7)]), Some(7.0));
    }

    #[test]
    fn adaptadores_nao_se_misturam_e_vale_o_mais_ocupado() {
        let linhas = [
            linha(&nome(1, A, 0, "3D"), 10),
            linha(&nome(2, B, 0, "3D"), 10),
            linha(&nome(3, B, 0, "3D"), 12),
        ];
        // A = 10, B = 22: somar tudo daria 32 e esconderia que são placas diferentes
        assert_eq!(agregar(&linhas), Some(22.0));
    }

    #[test]
    fn limita_a_100_e_ignora_nome_fora_do_formato() {
        let linhas = [linha(&nome(1, A, 0, "3D"), 80), linha(&nome(2, A, 0, "3D"), 70)];
        assert_eq!(agregar(&linhas), Some(100.0));
        assert_eq!(agregar(&[linha("_Total", 50), linha("pid_1_luid_x_phys_0", 9), linha("", 3)]), None);
        assert_eq!(agregar(&[]), None);
    }

    #[test]
    fn utilizacao_nula_descarta_a_linha_em_vez_de_virar_zero() {
        let validas = linhas_validas(vec![
            (Some(nome(1, A, 0, "3D")), None),
            (Some(nome(2, A, 0, "3D")), Some(12)),
            (None, Some(50)),
        ]);
        assert_eq!(validas, vec![linha(&nome(2, A, 0, "3D"), 12)]);
        // só linhas nulas: sem dados, nunca 0%
        assert_eq!(agregar(&linhas_validas(vec![(Some(nome(1, A, 0, "3D")), None)])), None);
    }

    #[test]
    fn gpu_parada_e_zero_e_nao_ausente() {
        assert_eq!(agregar(&[linha(&nome(1, A, 0, "3D"), 0)]), Some(0.0));
    }

    #[test]
    fn interpretar_da_o_motivo_e_o_detalhe_tecnico_quando_nao_ha_leitura() {
        let erro = interpretar(Err("consulta GPUEngine: HRESULT Call failed with: 0x80041010".into()));
        assert_eq!((erro.uso_pct, erro.motivo), (None, Some(CONTADOR_INDISPONIVEL)));
        assert_eq!(erro.detalhe.as_deref(), Some("consulta GPUEngine: HRESULT Call failed with: 0x80041010"));
        assert_eq!(interpretar(Ok(vec![])).motivo, Some(SEM_DADOS));
        let boa = interpretar(Ok(vec![linha(&nome(1, A, 0, "3D"), 12)]));
        assert_eq!((boa.uso_pct, boa.motivo, boa.detalhe), (Some(12.0), None, None));
    }

    #[test]
    fn sem_windows_a_leitura_vem_com_motivo() {
        if cfg!(not(windows)) {
            let l = ler();
            assert_eq!((l.uso_pct, l.motivo), (None, Some(SEM_LEITURA_NO_SISTEMA)));
        }
    }
}
