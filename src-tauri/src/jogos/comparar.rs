//! A comparação do "Vai rodar?" (RN26): pura, sem ler o sistema. Recebe o que foi lido do
//! computador (`Hardware`) e os requisitos do jogo, e devolve o semáforo com cada critério à
//! vista. Nunca produz FPS: a faixa só vem do catálogo, de jogos da lista curada.

use super::catalogo::{self, VERSAO_CATALOGO};
use super::niveis::{self, Placa};
use super::tipos::{Avaliacao, Criterio, Jogo, Requisitos, ResultadoCriterio, SoMinimo, Veredito};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeituraGpu {
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Placa { nome: String, vram_mb: Option<u64>, vram_truncada: bool },
    /// O sistema respondeu e não há placa de vídeo na lista
    Nenhuma,
    /// A leitura falhou ou expirou
    Erro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDisco {
    Ssd,
    Hdd,
    Desconhecido,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeituraDisco {
    pub livre_gb: u64,
    pub tipo: TipoDisco,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoLido {
    Windows10,
    Windows11,
    /// Windows de versão que o app não identificou
    WindowsOutro,
    /// macOS, Linux ou outro: o catálogo só tem requisitos de Windows
    Outro(String),
}

/// O que foi lido deste computador. `None` = a leitura falhou
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hardware {
    pub cpu: Option<String>,
    pub gpu: LeituraGpu,
    pub ram_mb: Option<u64>,
    pub disco: Option<LeituraDisco>,
    pub so: Option<SoLido>,
    /// Texto técnico da falha de leitura, para "Ver detalhes"
    pub detalhe_erro: Option<String>,
}

impl Hardware {
    /// Nada foi lido (leitura expirada ou com pânico)
    pub fn nao_lido(detalhe: impl Into<String>) -> Self {
        Hardware { cpu: None, gpu: LeituraGpu::Erro, ram_mb: None, disco: None, so: None, detalhe_erro: Some(detalhe.into()) }
    }
}

/// Nome do processador sem marca registrada, frequência e "8-Core Processor"
pub fn limpar_nome_cpu(nome: &str) -> String {
    let sem_marcas = nome.replace("(R)", "").replace("(r)", "").replace("(TM)", "").replace("(tm)", "");
    let ate_arroba = sem_marcas.split(" @").next().unwrap_or("");
    ate_arroba
        .split_whitespace()
        .filter(|p| !p.eq_ignore_ascii_case("cpu") && !p.eq_ignore_ascii_case("processor") && !p.to_lowercase().ends_with("-core"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn lista_pt(itens: &[&str]) -> String {
    match itens {
        [] => String::new(),
        [um] => (*um).to_string(),
        [resto @ .., ultimo] => format!("{} e {ultimo}", resto.join(", ")),
    }
}

fn gb(mb: u64) -> u64 {
    (mb as f64 / 1024.0).round() as u64
}

/// Compara um valor com os dois degraus: o recomendado vale mais que o mínimo
fn comparar_valor(valor: u64, minimo: u64, recomendado: u64) -> ResultadoCriterio {
    if valor >= recomendado {
        ResultadoCriterio::AtendeRecomendado
    } else if valor >= minimo {
        ResultadoCriterio::SoMinimo
    } else {
        ResultadoCriterio::AbaixoMinimo
    }
}

fn nivel_texto(nivel: Option<u8>) -> String {
    nivel.map_or_else(|| "fora da tabela de níveis".to_string(), |n| format!("nível {n} de 10"))
}

struct Gpu {
    nome: Option<String>,
    nivel: Option<u8>,
    vram_mb: Option<u64>,
    compartilhada: bool,
    informada: bool,
    erro: bool,
}

/// A GPU que vale para a comparação: a escolhida pelo usuário, senão a lida
fn resolver_gpu(hw: &Hardware, informada: Option<&Placa>) -> Gpu {
    if let Some(p) = informada {
        return Gpu {
            nome: Some(p.nome.to_string()),
            nivel: Some(p.nivel),
            vram_mb: Some(u64::from(p.vram_gb) * 1024),
            compartilhada: false,
            informada: true,
            erro: false,
        };
    }
    match &hw.gpu {
        LeituraGpu::Erro => Gpu { nome: None, nivel: None, vram_mb: None, compartilhada: false, informada: false, erro: true },
        LeituraGpu::Nenhuma => Gpu { nome: None, nivel: None, vram_mb: None, compartilhada: false, informada: false, erro: false },
        LeituraGpu::Placa { nome, vram_mb, vram_truncada } => {
            let tabela = niveis::achar_placa(nome);
            let vram = match (tabela, *vram_mb) {
                // PREMISSA: no Apple Silicon a memória é unificada; conta metade da RAM como "VRAM"
                (Some(t), _) if t.vram_gb == 0 => hw.ram_mb.map(|r| r / 2),
                // Valor do WMI (AdapterRAM, 32 bits) trava em 4 GB: vale a tabela, se achou o modelo.
                // A VRAM lida do registro (64 bits) não é truncada e vale como veio
                (Some(t), Some(_)) if *vram_truncada => Some(u64::from(t.vram_gb) * 1024),
                (Some(t), None) => Some(u64::from(t.vram_gb) * 1024),
                // Modelo fora da tabela e valor no teto do WMI: provavelmente cortado, não serve
                (None, Some(_)) if *vram_truncada => None,
                (_, v) => v,
            };
            Gpu {
                nome: Some(nome.trim().to_string()),
                nivel: tabela.map(|t| t.nivel),
                vram_mb: vram,
                compartilhada: tabela.is_some_and(|t| t.integrada),
                informada: false,
                erro: false,
            }
        }
    }
}

fn criterio(id: &'static str, rotulo: &'static str, seu_pc: Option<String>, detalhe: Option<String>, minimo: String, recomendado: String, resultado: ResultadoCriterio) -> Criterio {
    Criterio { id, rotulo, seu_pc, detalhe, minimo, recomendado, resultado }
}

fn criterio_nivel(id: &'static str, rotulo: &'static str, nome: Option<String>, nivel: Option<u8>, lido: bool, extra: Option<&str>, min: &str, rec: &str, nivel_de: &dyn Fn(&str) -> Option<u8>) -> Criterio {
    let (n_min, n_rec) = (niveis::nivel_do_requisito(min, nivel_de), niveis::nivel_do_requisito(rec, nivel_de));
    let resultado = match (nome.as_ref(), nivel, n_min, n_rec) {
        (None, ..) if !lido => ResultadoCriterio::NaoLido,
        (None, ..) => ResultadoCriterio::NaoSeiAvaliar,
        (Some(_), Some(n), Some(a), Some(b)) => comparar_valor(n.into(), a.into(), b.into()),
        _ => ResultadoCriterio::NaoSeiAvaliar,
    };
    let detalhe = nome.as_ref().map(|_| match extra {
        Some(e) => format!("{e} · {}", nivel_texto(nivel)),
        None => nivel_texto(nivel),
    });
    criterio(id, rotulo, nome, detalhe, min.to_string(), rec.to_string(), resultado)
}

fn texto_disco(r: &Requisitos) -> String {
    if r.ssd { format!("{} GB SSD", r.disco_gb) } else { format!("{} GB", r.disco_gb) }
}

fn criterio_disco(hw: &Hardware, m: &Requisitos, r: &Requisitos) -> Criterio {
    let (seu_pc, resultado) = match hw.disco {
        None => (None, ResultadoCriterio::NaoLido),
        Some(d) => {
            let tipo = match d.tipo {
                TipoDisco::Ssd => "SSD",
                TipoDisco::Hdd => "HDD",
                TipoDisco::Desconhecido => "Disco",
            };
            // PREMISSA: disco de tipo não identificado não cumpre "SSD" (o mais cauteloso)
            let cumpre = |req: &Requisitos| d.livre_gb >= u64::from(req.disco_gb) && (!req.ssd || d.tipo == TipoDisco::Ssd);
            let resultado = if cumpre(r) {
                ResultadoCriterio::AtendeRecomendado
            } else if cumpre(m) {
                ResultadoCriterio::SoMinimo
            } else {
                ResultadoCriterio::AbaixoMinimo
            };
            (Some(format!("{tipo} · {} GB livres", d.livre_gb)), resultado)
        }
    };
    criterio("disco", "Disco", seu_pc, None, texto_disco(m), texto_disco(r), resultado)
}

fn criterio_so(hw: &Hardware, m: &Requisitos, r: &Requisitos) -> Criterio {
    let (seu_pc, detalhe, resultado) = match &hw.so {
        None => (None, None, ResultadoCriterio::NaoLido),
        Some(so @ (SoLido::Windows10 | SoLido::Windows11)) => {
            let (nome, versao) = if *so == SoLido::Windows10 { ("Windows 10", SoMinimo::Win10) } else { ("Windows 11", SoMinimo::Win11) };
            let resultado = if versao >= r.so {
                ResultadoCriterio::AtendeRecomendado
            } else if versao >= m.so {
                ResultadoCriterio::SoMinimo
            } else {
                ResultadoCriterio::AbaixoMinimo
            };
            (Some(nome.to_string()), None, resultado)
        }
        Some(SoLido::WindowsOutro) => (Some("Windows".into()), Some("versão não identificada".into()), ResultadoCriterio::NaoSeiAvaliar),
        Some(SoLido::Outro(nome)) => (Some(nome.clone()), Some("o catálogo só tem requisitos de Windows".into()), ResultadoCriterio::NaoSeiAvaliar),
    };
    criterio("so", "SO", seu_pc, detalhe, m.so.texto().into(), r.so.texto().into(), resultado)
}

fn criterio_numero(id: &'static str, rotulo: &'static str, valor_gb: Option<u64>, nao_lido: bool, m: u32, r: u32, extra: Option<&str>) -> Criterio {
    let (seu_pc, resultado) = match valor_gb {
        Some(v) => (Some(format!("{v} GB")), comparar_valor(v, m.into(), r.into())),
        None if nao_lido => (None, ResultadoCriterio::NaoLido),
        None => (None, ResultadoCriterio::NaoSeiAvaliar),
    };
    criterio(id, rotulo, seu_pc, extra.map(String::from), format!("{m} GB"), format!("{r} GB"), resultado)
}

/// Os seis critérios, na ordem da tabela da tela
pub fn comparar_criterios(jogo: &Jogo, hw: &Hardware, informada: Option<&Placa>) -> Vec<Criterio> {
    let (m, r) = (&jogo.minimo, &jogo.recomendado);
    let gpu = resolver_gpu(hw, informada);
    let cpu_nome = hw.cpu.as_deref().map(limpar_nome_cpu).filter(|n| !n.is_empty());
    let cpu_nivel = cpu_nome.as_deref().and_then(niveis::nivel_cpu);
    let gpu_de = |t: &str| niveis::achar_placa(t).map(|p| p.nivel);

    let extra_gpu = gpu.informada.then_some("informada por você");
    let mut vram = criterio_numero("vram", "VRAM", gpu.vram_mb.map(gb), gpu.erro, m.vram_gb, r.vram_gb, None);
    if gpu.compartilhada {
        vram.seu_pc = vram.seu_pc.map(|v| format!("{v} (compartilhada)"));
    }

    vec![
        criterio_nivel("cpu", "CPU", cpu_nome.clone(), cpu_nivel, cpu_nome.is_some(), None, m.cpu, r.cpu, &niveis::nivel_cpu),
        criterio_nivel("gpu", "GPU", gpu.nome.clone(), gpu.nivel, !gpu.erro, extra_gpu, m.gpu, r.gpu, &gpu_de),
        vram,
        criterio_numero("ram", "RAM", hw.ram_mb.map(gb), true, m.ram_gb, r.ram_gb, None),
        criterio_disco(hw, m, r),
        criterio_so(hw, m, r),
    ]
}

/// O que cada critério pede, para "o que mudaria o resultado"
fn remedio(id: &str) -> &'static str {
    match id {
        "cpu" => "um processador mais forte",
        "gpu" => "uma placa de vídeo mais forte",
        "vram" => "mais memória de vídeo",
        "ram" => "mais RAM",
        "disco" => "mais espaço livre, sendo SSD quando o jogo pede (a Limpeza de disco pode ajudar)",
        _ => "uma versão mais nova do Windows",
    }
}

fn plural(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

pub fn avaliar(jogo: &Jogo, hw: &Hardware, informada: Option<&Placa>) -> Avaliacao {
    let criterios = comparar_criterios(jogo, hw, informada);
    let com = |r: ResultadoCriterio| -> Vec<&Criterio> { criterios.iter().filter(|c| c.resultado == r).collect() };
    let rotulos = |v: &[&Criterio]| lista_pt(&v.iter().map(|c| c.rotulo).collect::<Vec<_>>());

    let nao_lidos = com(ResultadoCriterio::NaoLido);
    let abaixo = com(ResultadoCriterio::AbaixoMinimo);
    let sem_aval = com(ResultadoCriterio::NaoSeiAvaliar);
    let minimos = com(ResultadoCriterio::SoMinimo);

    let (veredito, resumo) = if !nao_lidos.is_empty() {
        (Veredito::NaoSeiAvaliar, format!("Sem leitura completa de {}. Nada é estimado no lugar.", rotulos(&nao_lidos)))
    } else if !abaixo.is_empty() {
        (Veredito::ProvavelmenteNaoRoda, format!("{} abaixo do mínimo: {}.", plural(abaixo.len(), "critério", "critérios"), rotulos(&abaixo)))
    } else if !sem_aval.is_empty() {
        let outros = criterios.len() - sem_aval.len();
        (Veredito::NaoSeiAvaliar, format!("Não sei avaliar {}. Os outros {outros} critérios foram lidos e comparados.", rotulos(&sem_aval)))
    } else if !minimos.is_empty() {
        (Veredito::RodaComAjustes, format!("{} no mínimo: {}.", plural(minimos.len(), "critério", "critérios"), rotulos(&minimos)))
    } else {
        (Veredito::Roda, format!("Os {} critérios atendem o recomendado.", criterios.len()))
    };

    let erro_leitura = (!nao_lidos.is_empty()).then(|| format!("Não consegui ler {}.", rotulos(&nao_lidos)));
    let erro_detalhe = erro_leitura.as_ref().and(hw.detalhe_erro.clone());
    // Sem leitura completa não há estimativa nem ajuste; com tudo no recomendado não há o que ajustar
    let ajustes = jogo
        .ajustes
        .filter(|_| matches!(veredito, Veredito::RodaComAjustes | Veredito::ProvavelmenteNaoRoda))
        .map(String::from);
    let o_que_mudaria = (veredito == Veredito::ProvavelmenteNaoRoda).then(|| {
        let itens: Vec<&str> = abaixo.iter().map(|c| remedio(c.id)).collect();
        format!("O que mudaria o resultado: {}.", lista_pt(&itens))
    });

    Avaliacao {
        jogo: catalogo::resumo(jogo),
        veredito,
        resumo,
        criterios: criterios.clone(),
        // A faixa só entra com veredito (sem leitura completa não há estimativa) e para jogo da lista curada
        faixa_fps: jogo.faixa_fps.filter(|_| veredito != Veredito::NaoSeiAvaliar),
        placa_informada: informada.is_some(),
        erro_leitura,
        erro_detalhe,
        ajustes,
        medicao_propria: None,
        o_que_mudaria,
        versao_catalogo: VERSAO_CATALOGO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jogos::tipos::FaixaFps;

    fn jogo_teste() -> Jogo {
        Jogo {
            id: "teste",
            nome: "Jogo de Teste",
            steam_app_id: None,
            genero: "Teste",
            ano: 2024,
            minimo: Requisitos { cpu: "Core i5-8400", gpu: "GTX 1060 6GB", vram_gb: 4, ram_gb: 8, disco_gb: 60, ssd: false, so: SoMinimo::Win10 },
            recomendado: Requisitos { cpu: "Ryzen 5 3600", gpu: "RTX 2060", vram_gb: 6, ram_gb: 16, disco_gb: 60, ssd: true, so: SoMinimo::Win10 },
            faixa_fps: None,
            anticheat: None,
            ajustes: None,
        }
    }

    fn pc_bom() -> Hardware {
        Hardware {
            cpu: Some("AMD Ryzen 7 7800X3D 8-Core Processor".into()),
            gpu: LeituraGpu::Placa { nome: "NVIDIA GeForce RTX 4070".into(), vram_mb: Some(4095), vram_truncada: true },
            ram_mb: Some(32 * 1024),
            disco: Some(LeituraDisco { livre_gb: 410, tipo: TipoDisco::Ssd }),
            so: Some(SoLido::Windows11),
            detalhe_erro: None,
        }
    }

    fn resultado(a: &Avaliacao, id: &str) -> ResultadoCriterio {
        a.criterios.iter().find(|c| c.id == id).expect("critério").resultado
    }

    #[test]
    fn pc_forte_roda_com_os_seis_criterios_a_vista() {
        let a = avaliar(&jogo_teste(), &pc_bom(), None);
        assert_eq!(a.veredito, Veredito::Roda);
        assert_eq!(a.criterios.len(), 6);
        assert!(a.criterios.iter().all(|c| c.resultado == ResultadoCriterio::AtendeRecomendado));
        assert_eq!(a.resumo, "Os 6 critérios atendem o recomendado.");
        assert!(a.erro_leitura.is_none() && a.o_que_mudaria.is_none() && a.faixa_fps.is_none());
        // WMI trava em 4 GB: com o modelo na tabela vale a VRAM da tabela (12 GB)
        let vram = a.criterios.iter().find(|c| c.id == "vram").unwrap();
        assert_eq!(vram.seu_pc.as_deref(), Some("12 GB"));
        let cpu = &a.criterios[0];
        assert_eq!(cpu.seu_pc.as_deref(), Some("AMD Ryzen 7 7800X3D"));
        assert_eq!(cpu.detalhe.as_deref(), Some("nível 9 de 10"));
    }

    #[test]
    fn no_limite_do_minimo_roda_com_ajustes() {
        let hw = Hardware {
            cpu: Some("Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz".into()),
            gpu: LeituraGpu::Placa { nome: "NVIDIA GeForce GTX 1060 6GB".into(), vram_mb: Some(4095), vram_truncada: true },
            ram_mb: Some(8 * 1024),
            disco: Some(LeituraDisco { livre_gb: 60, tipo: TipoDisco::Hdd }),
            so: Some(SoLido::Windows10),
            detalhe_erro: None,
        };
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.veredito, Veredito::RodaComAjustes);
        // Valor exatamente igual ao mínimo atende o mínimo (limite fechado)
        assert_eq!(resultado(&a, "cpu"), ResultadoCriterio::SoMinimo);
        assert_eq!(resultado(&a, "gpu"), ResultadoCriterio::SoMinimo);
        assert_eq!(resultado(&a, "ram"), ResultadoCriterio::SoMinimo);
        // HDD não cumpre o "SSD" do recomendado, mas cumpre o mínimo
        assert_eq!(resultado(&a, "disco"), ResultadoCriterio::SoMinimo);
        assert_eq!(resultado(&a, "so"), ResultadoCriterio::AtendeRecomendado);
        assert_eq!(a.resumo, "4 critérios no mínimo: CPU, GPU, RAM e Disco.");
    }

    #[test]
    fn um_abaixo_do_minimo_basta_para_provavelmente_nao_roda() {
        let mut hw = pc_bom();
        hw.ram_mb = Some(4 * 1024);
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.veredito, Veredito::ProvavelmenteNaoRoda);
        assert_eq!(a.resumo, "1 critério abaixo do mínimo: RAM.");
        assert_eq!(a.o_que_mudaria.as_deref(), Some("O que mudaria o resultado: mais RAM."));
        // Disco pequeno cita a Limpeza
        let mut hw = pc_bom();
        hw.disco = Some(LeituraDisco { livre_gb: 59, tipo: TipoDisco::Ssd });
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(resultado(&a, "disco"), ResultadoCriterio::AbaixoMinimo);
        assert!(a.o_que_mudaria.unwrap().contains("Limpeza de disco"));
    }

    #[test]
    fn so_antigo_ou_de_outro_sistema() {
        let mut jogo = jogo_teste();
        jogo.recomendado.so = SoMinimo::Win11;
        let mut hw = pc_bom();
        hw.so = Some(SoLido::Windows10);
        assert_eq!(resultado(&avaliar(&jogo, &hw, None), "so"), ResultadoCriterio::SoMinimo);
        jogo.minimo.so = SoMinimo::Win11;
        assert_eq!(resultado(&avaliar(&jogo, &hw, None), "so"), ResultadoCriterio::AbaixoMinimo);
        // macOS: o catálogo só cobre Windows, então não há veredito
        hw.so = Some(SoLido::Outro("macOS".into()));
        let a = avaliar(&jogo, &hw, None);
        assert_eq!(resultado(&a, "so"), ResultadoCriterio::NaoSeiAvaliar);
        assert_eq!(a.veredito, Veredito::NaoSeiAvaliar);
        hw.so = Some(SoLido::WindowsOutro);
        assert_eq!(resultado(&avaliar(&jogo, &hw, None), "so"), ResultadoCriterio::NaoSeiAvaliar);
    }

    #[test]
    fn gpu_fora_da_tabela_nao_inventa_veredito() {
        let mut hw = pc_bom();
        hw.gpu = LeituraGpu::Placa { nome: "NVIDIA GeForce RTX 5070 Ti".into(), vram_mb: Some(4095), vram_truncada: true };
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.veredito, Veredito::NaoSeiAvaliar);
        assert_eq!(resultado(&a, "gpu"), ResultadoCriterio::NaoSeiAvaliar);
        // 4095 MB é o teto do WMI: sem o modelo na tabela não dá para confiar no valor
        assert_eq!(resultado(&a, "vram"), ResultadoCriterio::NaoSeiAvaliar);
        assert_eq!(a.criterios[1].detalhe.as_deref(), Some("fora da tabela de níveis"));
        assert!(a.resumo.starts_with("Não sei avaliar GPU"), "{}", a.resumo);
        assert!(a.erro_leitura.is_none());
        assert_eq!(resultado(&a, "cpu"), ResultadoCriterio::AtendeRecomendado);
    }

    #[test]
    fn vram_lida_do_registro_vale_mesmo_acima_de_4_gb_e_fora_da_tabela() {
        let mut hw = pc_bom();
        hw.gpu = LeituraGpu::Placa { nome: "NVIDIA GeForce RTX 5070 Ti".into(), vram_mb: Some(16384), vram_truncada: false };
        let gpu = resolver_gpu(&hw, None);
        assert_eq!(gpu.vram_mb, Some(16384));
    }

    #[test]
    fn sem_gpu_detectada_mostra_criterios_lidos_e_nao_sei() {
        let mut hw = pc_bom();
        hw.gpu = LeituraGpu::Nenhuma;
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.veredito, Veredito::NaoSeiAvaliar);
        assert_eq!(resultado(&a, "gpu"), ResultadoCriterio::NaoSeiAvaliar);
        assert_eq!(resultado(&a, "vram"), ResultadoCriterio::NaoSeiAvaliar);
        assert_eq!(resultado(&a, "cpu"), ResultadoCriterio::AtendeRecomendado);
        assert!(a.criterios[1].seu_pc.is_none());
    }

    #[test]
    fn placa_informada_completa_o_veredito_e_diz_que_veio_do_usuario() {
        let mut hw = pc_bom();
        hw.gpu = LeituraGpu::Nenhuma;
        let placa = niveis::placa_por_id("geforce-rtx-4070").unwrap();
        let a = avaliar(&jogo_teste(), &hw, Some(placa));
        assert_eq!(a.veredito, Veredito::Roda);
        assert!(a.placa_informada);
        assert_eq!(a.criterios[1].detalhe.as_deref(), Some("informada por você · nível 8 de 10"));
        assert_eq!(a.criterios[2].seu_pc.as_deref(), Some("12 GB"));
        // A placa informada vale mesmo quando a leitura da GPU falhou
        hw.gpu = LeituraGpu::Erro;
        assert_eq!(avaliar(&jogo_teste(), &hw, Some(placa)).veredito, Veredito::Roda);
    }

    #[test]
    fn placa_informada_fraca_derruba_o_veredito() {
        let mut hw = pc_bom();
        hw.gpu = LeituraGpu::Nenhuma;
        let placa = niveis::placa_por_id("geforce-gtx-650").unwrap();
        let a = avaliar(&jogo_teste(), &hw, Some(placa));
        assert_eq!(a.veredito, Veredito::ProvavelmenteNaoRoda);
        assert_eq!(resultado(&a, "gpu"), ResultadoCriterio::AbaixoMinimo);
        assert_eq!(resultado(&a, "vram"), ResultadoCriterio::AbaixoMinimo);
    }

    #[test]
    fn erro_de_leitura_nao_estima_nada_nem_com_outro_criterio_abaixo() {
        let hw = Hardware::nao_lido("A leitura expirou.");
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.veredito, Veredito::NaoSeiAvaliar);
        assert!(a.criterios.iter().all(|c| c.resultado == ResultadoCriterio::NaoLido && c.seu_pc.is_none()));
        let erro = a.erro_leitura.expect("erro de leitura");
        assert_eq!(erro, "Não consegui ler CPU, GPU, VRAM, RAM, Disco e SO.");
        assert_eq!(a.erro_detalhe.as_deref(), Some("A leitura expirou."));
        // Leitura parcial: o que deu para ler continua à vista, e o resto trava o veredito
        let mut hw = pc_bom();
        hw.disco = None;
        hw.ram_mb = Some(2 * 1024);
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.veredito, Veredito::NaoSeiAvaliar);
        assert_eq!(resultado(&a, "ram"), ResultadoCriterio::AbaixoMinimo);
        assert_eq!(resultado(&a, "disco"), ResultadoCriterio::NaoLido);
        assert_eq!(a.erro_leitura.unwrap(), "Não consegui ler Disco.");
    }

    #[test]
    fn faixa_de_fps_so_com_jogo_curado_e_com_veredito() {
        let mut jogo = jogo_teste();
        jogo.faixa_fps = Some(FaixaFps { min: 40, max: 55, contexto: "1080p, ajustes médios", confianca: "média" });
        assert_eq!(avaliar(&jogo, &pc_bom(), None).faixa_fps.map(|f| (f.min, f.max)), Some((40, 55)));
        assert!(avaliar(&jogo, &Hardware::nao_lido("x"), None).faixa_fps.is_none());
    }

    #[test]
    fn apple_silicon_usa_metade_da_ram_como_vram_e_marca_compartilhada() {
        let hw = Hardware {
            cpu: Some("Apple M2 Pro".into()),
            gpu: LeituraGpu::Placa { nome: "Apple M2 Pro".into(), vram_mb: None, vram_truncada: false },
            ram_mb: Some(16 * 1024),
            disco: Some(LeituraDisco { livre_gb: 300, tipo: TipoDisco::Ssd }),
            so: Some(SoLido::Outro("macOS".into())),
            detalhe_erro: None,
        };
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.criterios[2].seu_pc.as_deref(), Some("8 GB (compartilhada)"));
        assert_eq!(resultado(&a, "vram"), ResultadoCriterio::AtendeRecomendado);
    }

    #[test]
    fn gpu_integrada_e_compartilhada_e_abaixo_do_minimo() {
        let mut hw = pc_bom();
        hw.gpu = LeituraGpu::Placa { nome: "Intel(R) UHD Graphics 630".into(), vram_mb: Some(1024), vram_truncada: false };
        let a = avaliar(&jogo_teste(), &hw, None);
        assert_eq!(a.criterios[2].seu_pc.as_deref(), Some("1 GB (compartilhada)"));
        assert_eq!(a.veredito, Veredito::ProvavelmenteNaoRoda);
    }

    #[test]
    fn ram_arredonda_para_o_gb_mais_proximo() {
        let mut hw = pc_bom();
        // 16 GB instalados aparecem como ~15,9 GB: não pode cair abaixo de 16
        hw.ram_mb = Some(16_300);
        assert_eq!(resultado(&avaliar(&jogo_teste(), &hw, None), "ram"), ResultadoCriterio::AtendeRecomendado);
        hw.ram_mb = Some(0);
        assert_eq!(resultado(&avaliar(&jogo_teste(), &hw, None), "ram"), ResultadoCriterio::AbaixoMinimo);
    }

    #[test]
    fn nome_da_cpu_sai_limpo() {
        assert_eq!(limpar_nome_cpu("Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz"), "Intel Core i5-8400");
        assert_eq!(limpar_nome_cpu("AMD Ryzen 5 3600 6-Core Processor"), "AMD Ryzen 5 3600");
        assert_eq!(limpar_nome_cpu("Apple M2 Pro"), "Apple M2 Pro");
        assert_eq!(limpar_nome_cpu(""), "");
    }

    #[test]
    fn lista_em_portugues() {
        assert_eq!(lista_pt(&[]), "");
        assert_eq!(lista_pt(&["GPU"]), "GPU");
        assert_eq!(lista_pt(&["GPU", "VRAM"]), "GPU e VRAM");
        assert_eq!(lista_pt(&["CPU", "GPU", "RAM"]), "CPU, GPU e RAM");
    }

    #[test]
    fn todo_jogo_do_catalogo_roda_no_pc_topo_e_nao_roda_no_pc_minimo_de_tudo() {
        for j in catalogo::JOGOS {
            assert_eq!(avaliar(j, &pc_bom(), None).veredito, Veredito::Roda, "{}", j.nome);
            let fraco = Hardware {
                cpu: Some("Intel Celeron G3900".into()),
                gpu: LeituraGpu::Placa { nome: "Intel(R) HD Graphics 620".into(), vram_mb: Some(1024), vram_truncada: false },
                ram_mb: Some(2048),
                disco: Some(LeituraDisco { livre_gb: 10, tipo: TipoDisco::Hdd }),
                so: Some(SoLido::Windows10),
                detalhe_erro: None,
            };
            assert_eq!(avaliar(j, &fraco, None).veredito, Veredito::ProvavelmenteNaoRoda, "{}", j.nome);
        }
    }
}
