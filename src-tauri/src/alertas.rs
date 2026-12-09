//! Notificação nativa quando uma métrica entra em Crítico (RN03 e RN17). Só a decisão e o
//! texto: quem envia é a tarefa de coleta.

use crate::coleta::coletor::Leituras;
use std::time::{Duration, Instant};

// PREMISSA: só o nível Crítico notifica; Atenção fica na tela (RN17)
// PREMISSA: nova notificação só depois de a métrica cair mais de 5 pontos (% ou °C) abaixo
// do limite, para não repetir quando o valor oscila em torno dele
const FOLGA: f32 = 5.0;
// PREMISSA: no mínimo 5 min entre duas notificações da mesma métrica
const INTERVALO_MINIMO: Duration = Duration::from_secs(300);

#[derive(Clone, Copy)]
enum Unidade {
    Percentual,
    Celsius,
}

#[derive(Clone, Copy)]
struct Limite {
    titulo: &'static str,
    nome: &'static str,
    critico: f32,
    unidade: Unidade,
}

const fn limite(titulo: &'static str, nome: &'static str, critico: f32, unidade: Unidade) -> Limite {
    Limite { titulo, nome, critico, unidade }
}

// Os mesmos valores "Crit" da tela Configurações (LIMIARES em regras-detalhe.ts)
const CPU_USO: Limite = limite("uso da CPU", "CPU", 90.0, Unidade::Percentual);
const CPU_TEMPERATURA: Limite = limite("temperatura da CPU", "CPU", 85.0, Unidade::Celsius);
const GPU_TEMPERATURA: Limite = limite("temperatura da GPU", "GPU", 85.0, Unidade::Celsius);
const RAM_USO: Limite = limite("uso da RAM", "RAM", 90.0, Unidade::Percentual);
const DISCO_USO: Limite = limite("uso do disco", "Disco", 95.0, Unidade::Percentual);

#[derive(Debug, PartialEq)]
pub struct Aviso {
    pub titulo: String,
    pub texto: String,
}

#[derive(Default, Clone, Copy)]
struct Situacao {
    avisado: bool,
    ultimo_aviso: Option<Instant>,
}

impl Situacao {
    fn avaliar(&mut self, limite: Limite, valor: Option<f32>, agora: Instant) -> Option<Aviso> {
        // Leitura com falha não notifica nem conta como volta ao normal
        let valor = valor.filter(|v| v.is_finite())?;
        if valor < limite.critico - FOLGA {
            self.avisado = false;
        }
        let cedo_demais = self
            .ultimo_aviso
            .is_some_and(|antes| agora.saturating_duration_since(antes) < INTERVALO_MINIMO);
        // Cedo demais não marca como avisado: se continuar crítico, avisa ao fim do intervalo
        if valor < limite.critico || self.avisado || cedo_demais {
            return None;
        }
        self.avisado = true;
        self.ultimo_aviso = Some(agora);

        let unidade = match limite.unidade {
            Unidade::Percentual => "%",
            Unidade::Celsius => "°C",
        };
        let critico = limite.critico;
        Some(Aviso {
            titulo: format!("Crítico: {}", limite.titulo),
            texto: format!(
                "{} em {valor:.0}{unidade} — acima do limite configurado de {critico:.0}{unidade}",
                limite.nome
            ),
        })
    }
}

#[derive(Default)]
pub struct Alertas {
    cpu_uso: Situacao,
    cpu_temperatura: Situacao,
    gpu_temperatura: Situacao,
    ram_uso: Situacao,
    disco_uso: Situacao,
}

impl Alertas {
    /// Os avisos que esta amostra faz disparar
    pub fn avaliar(&mut self, l: &Leituras, agora: Instant) -> Vec<Aviso> {
        // PREMISSA: no disco vale o maior volume, como no Dashboard e no histórico; imagens
        // montadas (.dmg) vivem cheias e gerariam alarme falso
        let disco = l
            .discos
            .iter()
            .reduce(|maior, d| if d.total_gb > maior.total_gb { d } else { maior });

        [
            self.cpu_uso.avaliar(CPU_USO, Some(l.cpu.uso_total), agora),
            self.cpu_temperatura.avaliar(CPU_TEMPERATURA, l.cpu.temperatura_c, agora),
            self.gpu_temperatura.avaliar(GPU_TEMPERATURA, l.gpu.temperatura_c, agora),
            self.ram_uso.avaliar(RAM_USO, Some(l.ram.uso_pct), agora),
            self.disco_uso.avaliar(DISCO_USO, disco.map(|d| d.uso_pct), agora),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depois(inicio: Instant, segundos: u64) -> Instant {
        inicio + Duration::from_secs(segundos)
    }

    #[test]
    fn notifica_uma_vez_ao_chegar_ao_limite_e_nao_repete() {
        let mut s = Situacao::default();
        let t = Instant::now();

        assert_eq!(s.avaliar(CPU_TEMPERATURA, Some(84.9), t), None);
        assert_eq!(
            s.avaliar(CPU_TEMPERATURA, Some(85.0), depois(t, 1)),
            Some(Aviso {
                titulo: "Crítico: temperatura da CPU".into(),
                texto: "CPU em 85°C — acima do limite configurado de 85°C".into(),
            })
        );
        // Mesmo passado o intervalo, continuar acima não repete
        for segundos in [2, 301, 3600] {
            assert_eq!(s.avaliar(CPU_TEMPERATURA, Some(99.0), depois(t, segundos)), None);
        }
    }

    #[test]
    fn oscilar_dentro_da_folga_nao_rearma() {
        let mut s = Situacao::default();
        let t = Instant::now();
        assert!(s.avaliar(RAM_USO, Some(92.0), t).is_some());

        assert_eq!(s.avaliar(RAM_USO, Some(85.0), depois(t, 400)), None);
        assert_eq!(s.avaliar(RAM_USO, Some(92.0), depois(t, 401)), None);
    }

    #[test]
    fn volta_e_passa_de_novo_so_respeitando_o_intervalo_minimo() {
        let mut s = Situacao::default();
        let t = Instant::now();
        assert!(s.avaliar(RAM_USO, Some(92.0), t).is_some());
        assert_eq!(s.avaliar(RAM_USO, Some(84.9), depois(t, 10)), None);

        assert_eq!(s.avaliar(RAM_USO, Some(92.0), depois(t, 299)), None);
        // Continuou crítico até o fim do intervalo: avisa então
        let aviso = s.avaliar(RAM_USO, Some(93.0), depois(t, 300)).unwrap();
        assert_eq!(aviso.texto, "RAM em 93% — acima do limite configurado de 90%");
    }

    #[test]
    fn leitura_com_falha_nao_notifica_nem_rearma() {
        let mut s = Situacao::default();
        let t = Instant::now();
        for falha in [None, Some(f32::NAN), Some(f32::INFINITY)] {
            assert_eq!(s.avaliar(CPU_TEMPERATURA, falha, t), None);
        }
        assert!(s.avaliar(CPU_TEMPERATURA, Some(90.0), t).is_some());

        assert_eq!(s.avaliar(CPU_TEMPERATURA, None, depois(t, 400)), None);
        assert_eq!(s.avaliar(CPU_TEMPERATURA, Some(90.0), depois(t, 401)), None);
    }

    // A tela e a notificação não podem divergir: confere o valor Crit na fonte da UI
    #[test]
    fn limites_iguais_aos_da_ui() {
        let ui = include_str!("../../src/components/Detalhe/regras-detalhe.ts");
        for (chave, limite) in [
            ("cpuUso: { warn: 75", CPU_USO),
            ("temperatura: { warn: 70", CPU_TEMPERATURA),
            ("temperatura: { warn: 70", GPU_TEMPERATURA),
            ("ramUso: { warn: 75", RAM_USO),
            ("discoUso: { warn: 80", DISCO_USO),
        ] {
            let esperado = format!("{chave}, crit: {} }}", limite.critico);
            assert!(ui.contains(&esperado), "limite divergente da UI: {esperado}");
        }
    }
}
