use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntradaHealth {
    pub cpu_uso: Option<f32>, // None = sem leitura (RN14b): não pesa na nota, como a GPU
    pub cpu_temp: Option<f32>,
    pub gpu_uso: Option<f32>,
    pub ram_uso: f32,
    pub disco_uso: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum StatusHealth {
    Ok,
    Warn,
    Crit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoHealth {
    pub score: u32,
    pub status: StatusHealth,
    pub cpu_score: u32,
    pub gpu_score: u32,
    pub ram_score: u32,
    pub disco_score: u32,
}

/// Nota contínua (RN04): 100 até `ate_100`, cai em linha reta até 50 em `ponto_50`
/// e daí até 0 em `ponto_0`. Valor sem sentido (NaN) vale 0, o lado conservador.
fn nota_linear(valor: f32, ate_100: f32, ponto_50: f32, ponto_0: f32) -> u32 {
    let nota = if valor <= ate_100 {
        100.0
    } else if valor >= ponto_0 {
        0.0
    } else if valor <= ponto_50 {
        100.0 - 50.0 * (valor - ate_100) / (ponto_50 - ate_100)
    } else {
        50.0 * (ponto_0 - valor) / (ponto_0 - ponto_50)
    };
    if nota.is_nan() { 0 } else { nota.round() as u32 }
}

fn score_uso(uso: f32) -> u32 {
    nota_linear(uso, 60.0, 75.0, 90.0)
}

fn score_temp(temp: Option<f32>) -> u32 {
    temp.map_or(100, |t| nota_linear(t, 60.0, 70.0, 85.0))
}

fn score_disco(uso: f32) -> u32 {
    nota_linear(uso, 65.0, 80.0, 95.0)
}

pub fn calcular(entrada: &EntradaHealth) -> ResultadoHealth {
    // Componente sem nenhuma leitura não entra na média (RN04): os pesos dos demais são renormalizados
    let cpu_lida = entrada.cpu_uso.is_some() || entrada.cpu_temp.is_some();
    let gpu_lida = entrada.gpu_uso.is_some();
    let cpu_score = entrada.cpu_uso.map(score_uso).unwrap_or(100).min(score_temp(entrada.cpu_temp));
    let gpu_score = entrada.gpu_uso.map(score_uso).unwrap_or(100);
    let ram_score = score_uso(entrada.ram_uso);
    let disco_score = score_disco(entrada.disco_uso);
    // RN04: pesos 30/20/25/15 divididos pela soma dos pesos com leitura (90 com todos; a rede fica fora)
    let (peso_cpu, peso_gpu) = (if cpu_lida { 30 } else { 0 }, if gpu_lida { 20 } else { 0 });
    let soma = cpu_score * peso_cpu + gpu_score * peso_gpu + ram_score * 25 + disco_score * 15;
    let pesos = peso_cpu + peso_gpu + 25 + 15;
    let score = (soma as f32 / pesos as f32).round() as u32;

    let status = if score >= 80 { StatusHealth::Ok }
        else if score >= 50 { StatusHealth::Warn }
        else { StatusHealth::Crit };

    ResultadoHealth { score, status, cpu_score, gpu_score, ram_score, disco_score }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entrada_ok() -> EntradaHealth {
        EntradaHealth { cpu_uso: Some(50.0), cpu_temp: Some(60.0), gpu_uso: Some(40.0), ram_uso: 60.0, disco_uso: 50.0 }
    }

    #[test]
    fn score_ok_maquina_saudavel() {
        let r = calcular(&entrada_ok());
        assert_eq!(r.score, 100);
        assert_eq!(r.status, StatusHealth::Ok);
    }

    #[test]
    fn score_crit_cpu_quente() {
        let mut e = entrada_ok();
        e.cpu_temp = Some(90.0);
        let r = calcular(&e);
        assert_eq!(r.cpu_score, 0);
        assert!(r.score < 80);
    }

    #[test]
    fn score_warn_ram_alta() {
        let mut e = entrada_ok();
        // RAM > 90% zera o score de RAM: (30 + 20 + 15) / 0,90 = 72 (Atenção, RN04)
        e.ram_uso = 95.0;
        let r = calcular(&e);
        assert_eq!(r.ram_score, 0);
        assert_eq!(r.score, 72);
        assert_eq!(r.status, StatusHealth::Warn);
    }

    #[test]
    fn pesos_repartidos_sem_a_rede() {
        let com = |mudar: fn(&mut EntradaHealth)| {
            let mut e = entrada_ok();
            mudar(&mut e);
            calcular(&e).score
        };
        // Cada componente zerado tira exatamente o seu peso (30/20/25/15 sobre 90)
        assert_eq!(com(|e| e.cpu_uso = Some(95.0)), 67);
        assert_eq!(com(|e| e.gpu_uso = Some(95.0)), 78);
        assert_eq!(com(|e| e.ram_uso = 95.0), 72);
        assert_eq!(com(|e| e.disco_uso = 96.0), 83);
        // Sem a nota fixa da rede, tudo crítico dá zero
        assert_eq!(com(|e| {
            e.cpu_uso = Some(95.0);
            e.gpu_uso = Some(95.0);
            e.ram_uso = 95.0;
            e.disco_uso = 96.0;
        }), 0);
    }

    #[test]
    fn componente_sem_leitura_sai_da_media_e_os_pesos_se_renormalizam() {
        let mut e = entrada_ok();
        e.ram_uso = 95.0; // RAM zera: 25 dos 90
        e.cpu_uso = None;
        e.cpu_temp = None;
        // sem CPU: pesos 20+25+15 = 60; RAM crítica tira 25/60 = 41,7 pontos
        assert_eq!(calcular(&e).score, 58);
        e.gpu_uso = None;
        // sem CPU e GPU: 25+15 = 40; RAM crítica tira 25/40
        assert_eq!(calcular(&e).score, 38);
        // só a temperatura da CPU basta para a CPU contar
        e.cpu_temp = Some(90.0);
        assert_eq!(calcular(&e).cpu_score, 0);
    }

    #[test]
    fn rampa_de_uso_passa_pelas_ancoras_e_e_continua() {
        assert_eq!(score_uso(0.0), 100);
        assert_eq!(score_uso(60.0), 100);
        assert_eq!(score_uso(67.5), 75);
        assert_eq!(score_uso(75.0), 50);
        assert_eq!(score_uso(82.5), 25);
        assert_eq!(score_uso(90.0), 0);
        assert_eq!(score_uso(100.0), 0);
        // arredonda para o inteiro mais próximo (61% = 96,67)
        assert_eq!(score_uso(61.0), 97);
    }

    #[test]
    fn rampa_de_temperatura_passa_pelas_ancoras() {
        assert_eq!(score_temp(None), 100);
        assert_eq!(score_temp(Some(60.0)), 100);
        assert_eq!(score_temp(Some(65.0)), 75);
        assert_eq!(score_temp(Some(70.0)), 50);
        assert_eq!(score_temp(Some(77.5)), 25);
        assert_eq!(score_temp(Some(85.0)), 0);
        assert_eq!(score_temp(Some(110.0)), 0);
    }

    #[test]
    fn rampa_de_disco_passa_pelas_ancoras() {
        assert_eq!(score_disco(65.0), 100);
        assert_eq!(score_disco(72.5), 75);
        assert_eq!(score_disco(80.0), 50);
        assert_eq!(score_disco(87.5), 25);
        assert_eq!(score_disco(95.0), 0);
        assert_eq!(score_disco(100.0), 0);
    }

    #[test]
    fn nota_nunca_sobe_quando_o_uso_sobe() {
        let mut anterior = (100, 100, 100);
        for decimos in 0..=1000 {
            let v = decimos as f32 / 10.0;
            let atual = (score_uso(v), score_temp(Some(v)), score_disco(v));
            assert!(atual.0 <= anterior.0 && atual.1 <= anterior.1 && atual.2 <= anterior.2, "subiu em {v}");
            anterior = atual;
        }
    }

    #[test]
    fn valor_invalido_vale_zero() {
        assert_eq!(score_uso(f32::NAN), 0);
        assert_eq!(score_disco(f32::NAN), 0);
        assert_eq!(score_temp(Some(f32::NAN)), 0);
    }

    #[test]
    fn score_geral_e_continuo_e_cai_com_o_uso() {
        let mut e = entrada_ok();
        e.ram_uso = 67.5; // RAM 75: tira 25% de 25/90 = 6,9 pontos
        let r = calcular(&e);
        assert_eq!(r.ram_score, 75);
        assert_eq!(r.score, 93);
        e.ram_uso = 82.5;
        assert_eq!(calcular(&e).ram_score, 25);
        assert_eq!(calcular(&e).score, 79);
        assert_eq!(calcular(&e).status, StatusHealth::Warn);
    }

    #[test]
    fn resultado_nao_tem_nota_de_rede() {
        let json = serde_json::to_string(&calcular(&entrada_ok())).unwrap();
        assert!(!json.contains("rede"));
    }

    #[test]
    fn resultado_serializa() {
        let r = calcular(&entrada_ok());
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("score"));
        assert!(json.contains("100"));
    }
}
