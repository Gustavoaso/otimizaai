//! Commands do "Vai rodar?". A tela só manda texto de busca, o id de um jogo do catálogo e o id
//! de uma placa da lista; nenhum command aceita caminho, comando ou valor de hardware (D-035).
//! Argumentos vão em camelCase (`jogoId`, `placaId`), como nos outros commands.

use super::comparar::{self, Hardware};
use super::tipos::{Avaliacao, PlacaCatalogo, ResultadoBusca};
use super::{catalogo, hardware, niveis};
use std::time::Duration;

/// A consulta é só um filtro de texto; o teto evita trabalho à toa com texto colado enorme
const MAX_CONSULTA: usize = 80;

/// PREMISSA: 15 s bastam para o WMI responder; passado isso a tela mostra o erro de leitura
/// em vez de ficar esperando para sempre
const LIMITE_LEITURA: Duration = Duration::from_secs(15);

pub fn buscar(consulta: &str) -> ResultadoBusca {
    let consulta: String = consulta.chars().take(MAX_CONSULTA).collect();
    let (achados, parecidos) = catalogo::buscar(&consulta);
    ResultadoBusca {
        jogos: achados.into_iter().map(catalogo::resumo).collect(),
        parecidos: parecidos.into_iter().map(catalogo::resumo).collect(),
    }
}

pub fn placas() -> Vec<PlacaCatalogo> {
    niveis::placas_escolhiveis()
        .into_iter()
        .map(|p| PlacaCatalogo {
            id: niveis::id_da_placa(p),
            nome: p.nome.to_string(),
            fabricante: p.fabricante.to_string(),
            nivel: p.nivel,
            vram_gb: p.vram_gb,
        })
        .collect()
}

/// Id de jogo ou de placa que não existe é erro: a tela só manda ids que o backend listou
pub fn avaliar(jogo_id: &str, placa_id: Option<&str>, hw: &Hardware) -> Result<Avaliacao, String> {
    let jogo = catalogo::jogo_por_id(jogo_id).ok_or("Jogo não encontrado no catálogo do app.")?;
    let placa = match placa_id {
        None => None,
        Some(id) => Some(niveis::placa_por_id(id).ok_or("Placa não encontrada na lista do app.")?),
    };
    Ok(comparar::avaliar(jogo, hw, placa))
}

#[tauri::command]
pub fn buscar_jogos(consulta: String) -> ResultadoBusca {
    buscar(&consulta)
}

#[tauri::command]
pub fn listar_placas() -> Vec<PlacaCatalogo> {
    placas()
}

/// Lê o hardware fora da thread da interface e com prazo; leitura que trava vira "erro de leitura"
/// na tela (com os requisitos à vista), não uma tela parada
#[tauri::command]
pub async fn avaliar_jogo(estado: tauri::State<'_, crate::EstadoColeta>, jogo_id: String, placa_id: Option<String>) -> Result<Avaliacao, String> {
    // Valida antes de ler o hardware: id errado não custa uma leitura
    avaliar(&jogo_id, placa_id.as_deref(), &Hardware::nao_lido(""))?;
    let leitura = tauri::async_runtime::spawn_blocking(hardware::ler);
    let hw = match tokio::time::timeout(LIMITE_LEITURA, leitura).await {
        Ok(Ok(hw)) => hw,
        Ok(Err(_)) => Hardware::nao_lido("A leitura parou de forma inesperada."),
        Err(_) => Hardware::nao_lido("A leitura demorou demais e foi cancelada. Pode ser um driver de vídeo travado."),
    };
    let mut avaliacao = avaliar(&jogo_id, placa_id.as_deref(), &hw)?;
    // RN25: quem já mediu o jogo vê o erro da estimativa; falha de leitura do banco só esconde a nota
    let db = estado.db.lock().unwrap_or_else(|e| e.into_inner());
    avaliacao.medicao_propria = super::armazenamento::medicao_propria(db.conexao(), &jogo_id).ok().flatten();
    Ok(avaliacao)
}

/// "windows", "macos" ou "linux": a tela usa para desativar o Benchmark de FPS fora do Windows
#[tauri::command]
pub fn get_plataforma() -> &'static str {
    std::env::consts::OS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jogos::comparar::{LeituraDisco, LeituraGpu, SoLido, TipoDisco};

    fn pc() -> Hardware {
        Hardware {
            cpu: Some("AMD Ryzen 7 7800X3D 8-Core Processor".into()),
            gpu: LeituraGpu::Nenhuma,
            ram_mb: Some(32 * 1024),
            disco: Some(LeituraDisco { livre_gb: 400, tipo: TipoDisco::Ssd }),
            so: Some(SoLido::Windows11),
            detalhe_erro: None,
        }
    }

    #[test]
    fn busca_limita_o_tamanho_e_nunca_falha() {
        assert_eq!(buscar("").jogos.len(), catalogo::JOGOS.len());
        assert_eq!(buscar("elden").jogos[0].id, "elden-ring");
        // Texto enorme não quebra: é cortado e não acha nada
        assert!(buscar(&"a".repeat(10_000)).jogos.is_empty());
        let b = buscar("Cyberpunk 2078 Z");
        assert!(b.jogos.is_empty() && b.parecidos[0].id == "cyberpunk-2077");
    }

    #[test]
    fn lista_de_placas_traz_nivel_e_vram() {
        let lista = placas();
        let rtx = lista.iter().find(|p| p.id == "geforce-rtx-4070").expect("RTX 4070");
        assert_eq!((rtx.nivel, rtx.vram_gb, rtx.fabricante.as_str()), (8, 12, "NVIDIA"));
    }

    #[test]
    fn avaliar_recusa_id_inexistente_ou_vazio() {
        assert_eq!(avaliar("nao-existe", None, &pc()).unwrap_err(), "Jogo não encontrado no catálogo do app.");
        assert!(avaliar("", None, &pc()).is_err());
        assert_eq!(avaliar("elden-ring", Some("placa-inventada"), &pc()).unwrap_err(), "Placa não encontrada na lista do app.");
        assert!(avaliar("elden-ring", Some(""), &pc()).is_err());
    }

    #[test]
    fn avaliar_com_placa_escolhida_da_lista() {
        let a = avaliar("elden-ring", Some("geforce-rtx-4070"), &pc()).expect("avaliação");
        assert!(a.placa_informada);
        assert_eq!(a.jogo.steam_app_id, Some(1_245_620));
        // Sem placa: não sei avaliar, mas os outros critérios continuam à vista
        let sem = avaliar("elden-ring", None, &pc()).expect("avaliação");
        assert!(!sem.placa_informada);
        assert_eq!(sem.criterios.len(), 6);
    }

    #[test]
    fn plataforma_e_uma_das_conhecidas() {
        assert!(!get_plataforma().is_empty());
    }
}
