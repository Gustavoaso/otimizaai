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

fn score_uso(uso: f32) -> u32 {
    if uso > 90.0 { 0 } else if uso > 75.0 { 50 } else { 100 }
}

fn score_temp(temp: Option<f32>) -> u32 {
    match temp {
        None => 100,
        Some(t) => if t > 85.0 { 0 } else if t > 70.0 { 50 } else { 100 },
    }
}

pub fn calcular(entrada: &EntradaHealth) -> ResultadoHealth {
    let cpu_score = entrada.cpu_uso.map(score_uso).unwrap_or(100).min(score_temp(entrada.cpu_temp));
    let gpu_score = entrada.gpu_uso.map(score_uso).unwrap_or(100);
    let ram_score = score_uso(entrada.ram_uso);
    let disco_score = {
        let s = if entrada.disco_uso > 95.0 { 0 } else if entrada.disco_uso > 80.0 { 50 } else { 100 };
        s
    };
    // RN04: pesos 30/20/25/15 divididos por 0,90 (a rede fica fora da nota)
    let soma = cpu_score * 30 + gpu_score * 20 + ram_score * 25 + disco_score * 15;
    let score = (soma as f32 / 90.0).round() as u32;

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
