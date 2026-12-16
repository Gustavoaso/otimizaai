//! Catálogo curado de jogos populares (RN26, D-036): nome, código da Steam e requisitos de loja.
//! Sem rede. Só dados públicos de jogos, que não são dado pessoal.
//!
//! PREMISSA: os requisitos abaixo foram transcritos da página de cada jogo na loja de memória do
//! desenvolvedor, não conferidos linha a linha. Conferir cada um na página da loja antes de
//! publicar uma versão. Quando a loja traz duas opções ("A ou B"), o texto guarda as duas.
//! A lista de faixas de FPS (`faixa_fps`) começa vazia: ela só existe com medições próprias.

use super::niveis::normalizar;
use super::tipos::{Jogo, JogoResumo, Requisitos, SoMinimo};

pub const VERSAO_CATALOGO: &str = "2026.12";

const fn req(cpu: &'static str, gpu: &'static str, vram_gb: u32, ram_gb: u32, disco_gb: u32, ssd: bool) -> Requisitos {
    Requisitos { cpu, gpu, vram_gb, ram_gb, disco_gb, ssd, so: SoMinimo::Win10 }
}

const fn jogo(id: &'static str, nome: &'static str, steam: u32, genero: &'static str, ano: u16, minimo: Requisitos, recomendado: Requisitos) -> Jogo {
    Jogo { id, nome, steam_app_id: Some(steam), genero, ano, minimo, recomendado, faixa_fps: None, anticheat: None, ajustes: None }
}

/// Marca o jogo com o anticheat que ele usa (RN25: o teste de FPS fica desligado)
const fn com_anticheat(j: Jogo, anticheat: &'static str) -> Jogo {
    Jogo { anticheat: Some(anticheat), ..j }
}

// PREMISSA: anticheats de memória, a conferir na página de cada jogo. Na dúvida o jogo entra na
// lista, porque o erro mais seguro é desligar o teste de um jogo sem anticheat do que medir um com
pub const JOGOS: &[Jogo] = &[
    jogo("cyberpunk-2077", "Cyberpunk 2077", 1_091_500, "Ação e RPG", 2020,
        req("Core i7-6700 ou Ryzen 5 1600", "GTX 1060 6GB ou RX 580 8GB", 6, 12, 70, true),
        req("Core i7-12700 ou Ryzen 7 7800X3D", "RTX 2060 Super ou RX 5700 XT", 8, 16, 70, true)),
    com_anticheat(jogo("elden-ring", "Elden Ring", 1_245_620, "Ação e RPG", 2022,
        req("Core i5-8400 ou Ryzen 3 3300X", "GTX 1060 3GB ou RX 580 4GB", 3, 12, 60, false),
        req("Core i7-8700K ou Ryzen 5 3600X", "GTX 1070 8GB ou RX Vega 56 8GB", 8, 16, 60, false)), "Easy Anti-Cheat"),
    jogo("baldurs-gate-3", "Baldur's Gate 3", 1_086_940, "RPG", 2023,
        req("Core i5-4690 ou FX-4350", "GTX 970 ou RX 480 4GB", 4, 8, 150, false),
        req("Core i7-8700K ou Ryzen 5 3600", "RTX 2060 Super ou RX 5700 XT 8GB", 8, 16, 150, true)),
    jogo("red-dead-redemption-2", "Red Dead Redemption 2", 1_174_180, "Ação e aventura", 2019,
        req("Core i5-2500K ou FX-6300", "GTX 770 2GB ou R9 280 3GB", 2, 8, 150, false),
        req("Core i7-4770K ou Ryzen 5 1500X", "GTX 1060 6GB ou RX 480 4GB", 4, 12, 150, false)),
    com_anticheat(jogo("gta-v", "Grand Theft Auto V", 271_590, "Ação", 2015,
        req("Core 2 Quad Q6600 ou Phenom 9850", "GTX 660 2GB ou HD 7870 2GB", 2, 4, 105, false),
        req("Core i5-3470 ou FX-8350", "GTX 660 2GB ou HD 7870 2GB", 2, 8, 105, false)), "BattlEye"),
    jogo("hogwarts-legacy", "Hogwarts Legacy", 990_080, "Ação e RPG", 2023,
        req("Core i5-6600 ou Ryzen 5 1400", "GTX 960 4GB ou RX 470 4GB", 4, 16, 85, true),
        req("Core i7-8700 ou Ryzen 5 3600", "GTX 1080 Ti ou RX 5700 XT", 8, 16, 85, true)),
    com_anticheat(jogo("helldivers-2", "Helldivers 2", 553_850, "Tiro cooperativo", 2024,
        req("Core i7-4790K ou Ryzen 5 1500X", "GTX 1050 Ti ou RX 470", 4, 16, 100, true),
        req("Core i7-9700K ou Ryzen 7 3700X", "RTX 2060 ou RX 6600 XT", 8, 16, 100, true)), "nProtect GameGuard"),
    jogo("forza-horizon-5", "Forza Horizon 5", 1_551_360, "Corrida", 2021,
        req("Core i5-4460 ou Ryzen 3 1200", "GTX 970 ou RX 470", 2, 8, 110, false),
        req("Core i5-8400 ou Ryzen 5 1500X", "GTX 1070 ou RX 590", 4, 16, 110, false)),
];

pub fn resumo(j: &Jogo) -> JogoResumo {
    JogoResumo { id: j.id.into(), nome: j.nome.into(), steam_app_id: j.steam_app_id, genero: j.genero.into(), ano: j.ano }
}

pub fn jogo_por_id(id: &str) -> Option<&'static Jogo> {
    JOGOS.iter().find(|j| j.id == id)
}

/// Distância de edição entre duas palavras (inserir, apagar, trocar)
fn distancia(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut anterior: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut atual = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let troca = anterior[j] + usize::from(ca != *cb);
            atual.push(troca.min(anterior[j + 1] + 1).min(atual[j] + 1));
        }
        anterior = atual;
    }
    anterior[b.len()]
}

/// Palavras da busca que parecem alguma palavra do nome (iguais, ou com um erro de digitação
/// quando têm 5 letras ou mais)
fn palavras_parecidas(consulta: &[&str], nome: &str) -> usize {
    let palavras: Vec<&str> = nome.split(' ').collect();
    consulta
        .iter()
        .filter(|q| q.len() >= 3 && palavras.iter().any(|p| distancia(q, p) <= usize::from(q.len() >= 5)))
        .count()
}

/// Jogos cujo nome contém todas as palavras da busca (sem acento nem caixa). Busca vazia lista
/// todos. Sem resultado, devolve até 3 nomes parecidos
pub fn buscar(consulta: &str) -> (Vec<&'static Jogo>, Vec<&'static Jogo>) {
    let consulta = normalizar(consulta);
    if consulta.is_empty() {
        return (JOGOS.iter().collect(), Vec::new());
    }
    let palavras: Vec<&str> = consulta.split(' ').collect();
    let achados: Vec<&Jogo> = JOGOS.iter().filter(|j| {
        let nome = normalizar(j.nome);
        palavras.iter().all(|p| nome.contains(p))
    }).collect();
    if !achados.is_empty() {
        return (achados, Vec::new());
    }
    let mut parecidos: Vec<(usize, &Jogo)> = JOGOS
        .iter()
        .map(|j| (palavras_parecidas(&palavras, &normalizar(j.nome)), j))
        .filter(|(n, _)| *n > 0)
        .collect();
    parecidos.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.nome.cmp(b.1.nome)));
    (Vec::new(), parecidos.into_iter().take(3).map(|(_, j)| j).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jogos::niveis::{achar_placa, nivel_cpu, nivel_do_requisito};
    use std::collections::HashSet;

    #[test]
    fn todo_requisito_do_catalogo_tem_nivel_na_tabela() {
        for j in JOGOS {
            for (grau, r) in [("mínimo", j.minimo), ("recomendado", j.recomendado)] {
                assert!(nivel_do_requisito(r.cpu, nivel_cpu).is_some(), "{} {grau}: CPU fora da tabela: {}", j.nome, r.cpu);
                assert!(
                    nivel_do_requisito(r.gpu, |t| achar_placa(t).map(|p| p.nivel)).is_some(),
                    "{} {grau}: GPU fora da tabela: {}", j.nome, r.gpu
                );
            }
        }
    }

    #[test]
    fn recomendado_nunca_e_menor_que_o_minimo() {
        for j in JOGOS {
            let (m, r) = (j.minimo, j.recomendado);
            let cpu = |t| nivel_do_requisito(t, nivel_cpu).unwrap();
            let gpu = |t| nivel_do_requisito(t, |x| achar_placa(x).map(|p| p.nivel)).unwrap();
            assert!(cpu(r.cpu) >= cpu(m.cpu), "{}: CPU", j.nome);
            assert!(gpu(r.gpu) >= gpu(m.gpu), "{}: GPU", j.nome);
            assert!(r.vram_gb >= m.vram_gb && r.ram_gb >= m.ram_gb && r.disco_gb >= m.disco_gb, "{}", j.nome);
            assert!(r.so >= m.so, "{}: SO", j.nome);
        }
    }

    #[test]
    fn ids_unicos_e_codigos_da_steam_validos() {
        let ids: HashSet<_> = JOGOS.iter().map(|j| j.id).collect();
        assert_eq!(ids.len(), JOGOS.len());
        let apps: HashSet<_> = JOGOS.iter().filter_map(|j| j.steam_app_id).collect();
        assert_eq!(apps.len(), JOGOS.len());
        assert!(JOGOS.iter().all(|j| j.steam_app_id.is_some_and(|n| n > 0)));
        // A lista curada de faixas começa vazia: sem medição própria não há faixa
        assert!(JOGOS.iter().all(|j| j.faixa_fps.is_none()));
    }

    #[test]
    fn ajustes_so_existem_em_jogo_da_lista_curada() {
        assert!(JOGOS.iter().all(|j| j.ajustes.is_none() || j.faixa_fps.is_some()));
    }

    #[test]
    fn jogos_com_anticheat_ficam_com_o_teste_desligado() {
        let com: Vec<&str> = JOGOS.iter().filter(|j| j.anticheat.is_some()).map(|j| j.id).collect();
        assert_eq!(com, ["elden-ring", "gta-v", "helldivers-2"]);
        assert_eq!(jogo_por_id("elden-ring").unwrap().anticheat, Some("Easy Anti-Cheat"));
        assert!(jogo_por_id("cyberpunk-2077").unwrap().anticheat.is_none());
    }

    #[test]
    fn busca_vazia_lista_todos() {
        assert_eq!(buscar("").0.len(), JOGOS.len());
        assert_eq!(buscar("   ").0.len(), JOGOS.len());
    }

    #[test]
    fn busca_ignora_acento_caixa_e_ordem_das_palavras() {
        assert_eq!(buscar("CYBERPUNK").0[0].id, "cyberpunk-2077");
        assert_eq!(buscar("legacy hogwarts").0[0].id, "hogwarts-legacy");
        assert_eq!(buscar("baldur").0[0].id, "baldurs-gate-3");
        assert_eq!(buscar("grand theft").0.len(), 1);
    }

    #[test]
    fn busca_sem_resultado_sugere_parecidos_ou_nada() {
        let (achados, parecidos) = buscar("Cyberpunk 2078 Z");
        assert!(achados.is_empty());
        assert_eq!(parecidos[0].id, "cyberpunk-2077");
        let (achados, parecidos) = buscar("hellivers");
        assert!(achados.is_empty());
        assert_eq!(parecidos[0].id, "helldivers-2");
        // Nada parecido: lista de parecidos vazia, a tela explica
        let (achados, parecidos) = buscar("xyzzy qwerty");
        assert!(achados.is_empty() && parecidos.is_empty());
        // Símbolos puros viram busca vazia
        assert_eq!(buscar("!!!").0.len(), JOGOS.len());
    }

    #[test]
    fn distancia_de_edicao() {
        assert_eq!(distancia("ronin", "ronin"), 0);
        assert_eq!(distancia("hellivers", "helldivers"), 1);
        assert_eq!(distancia("", "abc"), 3);
    }

    #[test]
    fn jogo_por_id_exato() {
        assert!(jogo_por_id("elden-ring").is_some());
        assert!(jogo_por_id("Elden-Ring").is_none());
        assert!(jogo_por_id("").is_none());
    }
}
