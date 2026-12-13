//! Varredura de pasta (RN23, RN23a): só leitura, retomável e cancelável.
//!
//! As pastas ficam numa lista (`nos`), cada uma apontando para a pasta-mãe. Os arquivos não são
//! guardados um a um: cada pasta soma os seus ("Arquivos soltos"). A varredura anda em profundidade
//! com uma pilha de pastas por ler; cancelar só para de desempilhar, e continuar retoma do ponto
//! onde parou, sem reler nada.

use super::nuvem::eh_pasta_de_nuvem;
use serde::Serialize;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const INTERVALO_PROGRESSO: Duration = Duration::from_millis(200);
const MAIORES_NO_PROGRESSO: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    Completa,
    /// Lida só em parte (varredura cancelada): o tamanho é um mínimo
    Parcial,
    NaoAnalisada,
    Nuvem,
    SemAcesso,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Marca {
    Normal,
    Nuvem,
    SemAcesso,
}

struct No {
    nome: String,
    pai: Option<usize>,
    filhos: Vec<usize>,
    /// Pasta de primeiro nível (filha da raiz) a que este nó pertence; a raiz não tem
    topo: Option<usize>,
    marca: Marca,
    lido: bool,
    bytes_soltos: u64,
    itens_soltos: u64,
    modificado: Option<i64>,
    // Só nas pastas de primeiro nível: soma lida até agora e pastas ainda por ler
    acum_bytes: u64,
    pendentes: u64,
}

impl No {
    fn novo(nome: String, pai: Option<usize>, topo: Option<usize>, modificado: Option<i64>) -> Self {
        No {
            nome,
            pai,
            filhos: Vec::new(),
            topo,
            marca: Marca::Normal,
            lido: false,
            bytes_soltos: 0,
            itens_soltos: 0,
            modificado,
            acum_bytes: 0,
            pendentes: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ErroVarredura {
    /// "sem_permissao", "nuvem", "inexistente", "leitura" ou "ocupado"
    pub tipo: String,
    pub mensagem: String,
    pub caminho: String,
}

impl ErroVarredura {
    pub fn novo(tipo: &str, mensagem: impl Into<String>, caminho: &Path) -> Self {
        ErroVarredura {
            tipo: tipo.into(),
            mensagem: mensagem.into(),
            caminho: caminho.to_string_lossy().into_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fim {
    Concluida,
    Cancelada,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SituacaoParcial {
    Lendo,
    Concluida,
    NaFila,
}

#[derive(Debug, Clone, Serialize)]
pub struct MaiorParcial {
    pub nome: String,
    pub bytes: u64,
    pub situacao: SituacaoParcial,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progresso {
    pub itens: u64,
    pub bytes: u64,
    pub ignoradas: u64,
    pub segundos: f64,
    /// Pasta que está sendo lida agora
    pub atual: String,
    /// Estimativa pelo espaço usado do disco; None se o disco não foi identificado
    pub percentual: Option<f32>,
    /// Espaço usado do disco da pasta, base da estimativa; None se o disco não foi identificado
    pub disco_usado_bytes: Option<u64>,
    pub itens_por_segundo: u64,
    pub maiores: Vec<MaiorParcial>,
}

/// Soma de uma pasta e de tudo dentro dela
#[derive(Clone, Copy, Default)]
struct Total {
    bytes: u64,
    itens: u64,
    completo: bool,
    algum_lido: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TipoEntrada {
    Pasta,
    ArquivosSoltos,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entrada {
    /// None nos "Arquivos soltos", que não são pasta
    pub id: Option<usize>,
    pub nome: String,
    pub tipo: TipoEntrada,
    pub bytes: u64,
    pub itens: u64,
    pub situacao: Situacao,
    pub percentual: f32,
    /// Segundos desde 1970 (modificação da pasta)
    pub modificado: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemTrilha {
    /// None nas pastas acima da escolhida: o caminho aparece, mas elas não foram lidas
    pub id: Option<usize>,
    pub nome: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Nivel {
    pub id: usize,
    pub nome: String,
    pub caminho: String,
    pub trilha: Vec<ItemTrilha>,
    pub pai: Option<usize>,
    pub bytes: u64,
    pub itens: u64,
    pub completo: bool,
    pub entradas: Vec<Entrada>,
}

pub struct Varredura {
    raiz: PathBuf,
    nos: Vec<No>,
    pilha: Vec<usize>,
    itens: u64,
    bytes: u64,
    ignoradas: u64,
    decorrido: Duration,
    usado_disco: Option<u64>,
    totais: Option<Vec<Total>>,
    pub intervalo_progresso: Duration,
}

fn nome_da_raiz(raiz: &Path) -> String {
    rotulos_do_caminho(raiz).pop().unwrap_or_else(|| raiz.to_string_lossy().into_owned())
}

/// Nomes de cada degrau do caminho, do disco até a pasta ("Disco C:", "Users", "demo")
fn rotulos_do_caminho(caminho: &Path) -> Vec<String> {
    let mut rotulos = Vec::new();
    for componente in caminho.components() {
        match componente {
            Component::Prefix(p) => rotulos.push(format!("Disco {}", p.as_os_str().to_string_lossy())),
            Component::RootDir if rotulos.is_empty() => rotulos.push("Raiz".to_string()),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir => rotulos.push("..".to_string()),
            Component::Normal(n) => rotulos.push(n.to_string_lossy().into_owned()),
        }
    }
    rotulos
}

fn segundos_desde_1970(t: SystemTime) -> Option<i64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

impl Varredura {
    /// Confere a pasta (existe, não é nuvem, dá para ler) e prepara a varredura, sem ler nada ainda.
    /// `usado_disco` (bytes) só serve para estimar o percentual.
    pub fn nova(raiz: &Path, usado_disco: Option<u64>) -> Result<Self, ErroVarredura> {
        let nome = raiz.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Qualquer pasta do caminho conta (OneDrive/Documentos também é nuvem). Divide também
        // por `\` para caminho de Windows conferido em outro sistema.
        let dentro_de_nuvem = raiz.components().any(|c| match c {
            Component::Normal(n) => n.to_string_lossy().split('\\').any(eh_pasta_de_nuvem),
            _ => false,
        });
        if dentro_de_nuvem {
            return Err(ErroVarredura::novo(
                "nuvem",
                "É uma pasta de nuvem (OneDrive, iCloud, Dropbox ou Google Drive). Ela não é analisada para não baixar arquivos.",
                raiz,
            ));
        }
        match fs::read_dir(raiz) {
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                return Err(ErroVarredura::novo(
                    "sem_permissao",
                    "Sem permissão para ler esta pasta. Nada foi lido e nada foi alterado.",
                    raiz,
                ));
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(ErroVarredura::novo("inexistente", "A pasta não existe mais.", raiz));
            }
            Err(e) => {
                return Err(ErroVarredura::novo("leitura", format!("Não foi possível ler a pasta ({e})."), raiz));
            }
        }
        let modificado = fs::metadata(raiz).ok().and_then(|m| m.modified().ok()).and_then(segundos_desde_1970);
        Ok(Varredura {
            raiz: raiz.to_path_buf(),
            nos: vec![No::novo(nome_da_raiz(raiz), None, None, modificado)],
            pilha: vec![0],
            itens: 0,
            bytes: 0,
            ignoradas: 0,
            decorrido: Duration::ZERO,
            usado_disco,
            totais: None,
            intervalo_progresso: INTERVALO_PROGRESSO,
        })
    }

    pub fn raiz(&self) -> &Path {
        &self.raiz
    }

    pub fn itens(&self) -> u64 {
        self.itens
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn segundos(&self) -> f64 {
        self.decorrido.as_secs_f64()
    }

    /// Há pastas por ler (varredura cancelada que pode continuar)
    pub fn pode_continuar(&self) -> bool {
        !self.pilha.is_empty()
    }

    pub fn caminho(&self, id: usize) -> Option<PathBuf> {
        self.nos.get(id)?;
        let mut nomes = Vec::new();
        let mut atual = id;
        while let Some(pai) = self.nos[atual].pai {
            nomes.push(self.nos[atual].nome.as_str());
            atual = pai;
        }
        let mut caminho = self.raiz.clone();
        caminho.extend(nomes.iter().rev());
        Some(caminho)
    }

    /// Lê as pastas por ler até acabar ou até `cancelar` ser ligado (conferido entre uma pasta e outra).
    /// `progresso` é chamado a cada `intervalo_progresso`.
    pub fn executar(&mut self, cancelar: &AtomicBool, progresso: &mut dyn FnMut(&Progresso)) -> Fim {
        let inicio = Instant::now();
        let base = self.decorrido;
        let mut ultimo_aviso = inicio;
        self.totais = None;
        let fim = loop {
            if self.pilha.is_empty() {
                break Fim::Concluida;
            }
            if cancelar.load(Ordering::Relaxed) {
                break Fim::Cancelada;
            }
            let id = self.pilha.pop().unwrap_or(0);
            self.ler_pasta(id);
            if ultimo_aviso.elapsed() >= self.intervalo_progresso {
                ultimo_aviso = Instant::now();
                self.decorrido = base + inicio.elapsed();
                progresso(&self.progresso(id));
            }
        };
        self.decorrido = base + inicio.elapsed();
        fim
    }

    fn ler_pasta(&mut self, id: usize) {
        let caminho = self.caminho(id).unwrap_or_else(|| self.raiz.clone());
        let topo = self.nos[id].topo;
        self.nos[id].lido = true;
        if let Some(t) = topo {
            self.nos[t].pendentes = self.nos[t].pendentes.saturating_sub(1);
        }
        let Ok(entradas) = fs::read_dir(&caminho) else {
            // Sem permissão (ou a pasta sumiu no meio da leitura): fica como "Sem acesso" (RN23a)
            self.nos[id].marca = Marca::SemAcesso;
            self.ignoradas += 1;
            return;
        };
        let mut subpastas: Vec<(String, Option<i64>)> = Vec::new();
        for entrada in entradas.flatten() {
            let Ok(tipo) = entrada.file_type() else { continue };
            self.itens += 1;
            if tipo.is_symlink() {
                // Links simbólicos não são seguidos (RN23a): contam como item, sem tamanho
                self.ignoradas += 1;
                self.nos[id].itens_soltos += 1;
            } else if tipo.is_dir() {
                let modificado = entrada
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(segundos_desde_1970);
                subpastas.push((entrada.file_name().to_string_lossy().into_owned(), modificado));
            } else if tipo.is_file() {
                // PREMISSA: tamanho aparente do arquivo, não o espaço alocado em disco; hard links contam
                // em duplicidade. Confirmar com: dono
                let tamanho = entrada.metadata().map(|m| m.len()).unwrap_or(0);
                self.nos[id].bytes_soltos += tamanho;
                self.nos[id].itens_soltos += 1;
                self.bytes += tamanho;
                if let Some(t) = topo {
                    self.nos[t].acum_bytes += tamanho;
                }
            }
        }
        subpastas.sort_by(|a, b| a.0.cmp(&b.0));
        let mut novas = Vec::new();
        for (nome, modificado) in subpastas {
            let novo = self.nos.len();
            let topo_do_novo = if id == 0 { Some(novo) } else { topo };
            let nuvem = eh_pasta_de_nuvem(&nome);
            let mut no = No::novo(nome, Some(id), topo_do_novo, modificado);
            if nuvem {
                no.marca = Marca::Nuvem;
                no.lido = true;
                self.ignoradas += 1;
            }
            self.nos.push(no);
            self.nos[id].filhos.push(novo);
            if !nuvem {
                novas.push(novo);
                if let Some(t) = topo_do_novo {
                    self.nos[t].pendentes += 1;
                }
            }
        }
        // Empilha ao contrário: a primeira pasta em ordem alfabética é a primeira a ser lida
        self.pilha.extend(novas.into_iter().rev());
    }

    fn progresso(&self, atual: usize) -> Progresso {
        let topo_atual = self.nos.get(atual).and_then(|n| n.topo);
        let mut maiores: Vec<MaiorParcial> = self.nos[0]
            .filhos
            .iter()
            .filter(|&&f| self.nos[f].marca == Marca::Normal)
            .map(|&f| {
                let no = &self.nos[f];
                let situacao = if Some(f) == topo_atual && no.pendentes > 0 {
                    SituacaoParcial::Lendo
                } else if no.pendentes == 0 {
                    SituacaoParcial::Concluida
                } else {
                    SituacaoParcial::NaFila
                };
                MaiorParcial { nome: no.nome.clone(), bytes: no.acum_bytes, situacao }
            })
            .collect();
        maiores.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.nome.cmp(&b.nome)));
        maiores.truncate(MAIORES_NO_PROGRESSO);

        let segundos = self.decorrido.as_secs_f64();
        // PREMISSA: o percentual é bytes lidos / espaço usado do disco da pasta, travado em 99% até
        // acabar. Numa subpasta pequena ele fica baixo e salta para 100% no fim. Confirmar com: dono
        let percentual = self
            .usado_disco
            .filter(|&u| u > 0)
            .map(|u| ((self.bytes as f64 / u as f64) * 100.0).min(99.0) as f32);
        Progresso {
            itens: self.itens,
            bytes: self.bytes,
            ignoradas: self.ignoradas,
            segundos,
            atual: self.caminho(atual).unwrap_or_else(|| self.raiz.clone()).to_string_lossy().into_owned(),
            percentual,
            disco_usado_bytes: self.usado_disco.filter(|&u| u > 0),
            itens_por_segundo: if segundos > 0.0 { (self.itens as f64 / segundos) as u64 } else { 0 },
            maiores,
        }
    }

    fn totais(&mut self) -> &[Total] {
        if self.totais.is_none() {
            let mut totais: Vec<Total> = self
                .nos
                .iter()
                .map(|n| Total {
                    bytes: n.bytes_soltos,
                    itens: n.itens_soltos,
                    completo: n.lido,
                    algum_lido: n.lido && n.marca == Marca::Normal,
                })
                .collect();
            // Todo filho vem depois da mãe na lista: de trás para frente, cada pasta já está pronta
            // quando é somada à mãe
            for i in (1..self.nos.len()).rev() {
                if let Some(pai) = self.nos[i].pai {
                    let filho = totais[i];
                    let mae = &mut totais[pai];
                    mae.bytes += filho.bytes;
                    mae.itens += filho.itens + 1;
                    mae.completo &= filho.completo;
                    mae.algum_lido |= filho.algum_lido;
                }
            }
            self.totais = Some(totais);
        }
        self.totais.as_deref().unwrap_or(&[])
    }

    /// O conteúdo de uma pasta: subpastas e "Arquivos soltos", do maior para o menor
    pub fn nivel(&mut self, id: usize) -> Option<Nivel> {
        self.nos.get(id)?;
        let totais = self.totais().to_vec();
        let no = &self.nos[id];
        let total_pasta = totais[id];
        let mut entradas: Vec<Entrada> = no
            .filhos
            .iter()
            .map(|&f| {
                let filho = &self.nos[f];
                let t = totais[f];
                let situacao = match filho.marca {
                    Marca::Nuvem => Situacao::Nuvem,
                    Marca::SemAcesso => Situacao::SemAcesso,
                    Marca::Normal if !t.algum_lido => Situacao::NaoAnalisada,
                    Marca::Normal if !t.completo => Situacao::Parcial,
                    Marca::Normal => Situacao::Completa,
                };
                Entrada {
                    id: Some(f),
                    nome: filho.nome.clone(),
                    tipo: TipoEntrada::Pasta,
                    bytes: t.bytes,
                    itens: t.itens,
                    situacao,
                    percentual: percentual_de(t.bytes, total_pasta.bytes),
                    modificado: filho.modificado,
                }
            })
            .collect();
        if no.itens_soltos > 0 {
            entradas.push(Entrada {
                id: None,
                nome: "Arquivos soltos".to_string(),
                tipo: TipoEntrada::ArquivosSoltos,
                bytes: no.bytes_soltos,
                itens: no.itens_soltos,
                situacao: Situacao::Completa,
                percentual: percentual_de(no.bytes_soltos, total_pasta.bytes),
                modificado: None,
            });
        }
        // Lidas primeiro (maiores no topo); depois as que não entram na conta
        let grupo = |s: Situacao| match s {
            Situacao::Completa | Situacao::Parcial => 0,
            Situacao::NaoAnalisada => 1,
            Situacao::Nuvem => 2,
            Situacao::SemAcesso => 3,
        };
        entradas.sort_by(|a, b| {
            grupo(a.situacao)
                .cmp(&grupo(b.situacao))
                .then_with(|| b.bytes.cmp(&a.bytes))
                .then_with(|| a.nome.cmp(&b.nome))
        });
        Some(Nivel {
            id,
            nome: no.nome.clone(),
            caminho: self.caminho(id)?.to_string_lossy().into_owned(),
            trilha: self.trilha(id),
            pai: no.pai,
            bytes: total_pasta.bytes,
            itens: total_pasta.itens,
            completo: total_pasta.completo,
            entradas,
        })
    }

    fn trilha(&self, id: usize) -> Vec<ItemTrilha> {
        let mut rotulos = rotulos_do_caminho(&self.raiz);
        let nome_raiz = rotulos.pop().unwrap_or_default();
        let mut trilha: Vec<ItemTrilha> = rotulos.into_iter().map(|nome| ItemTrilha { id: None, nome }).collect();
        trilha.push(ItemTrilha { id: Some(0), nome: nome_raiz });
        let mut abaixo = Vec::new();
        let mut atual = id;
        while atual != 0 {
            abaixo.push(ItemTrilha { id: Some(atual), nome: self.nos[atual].nome.clone() });
            atual = self.nos[atual].pai.unwrap_or(0);
        }
        trilha.extend(abaixo.into_iter().rev());
        trilha
    }
}

fn percentual_de(parte: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { (parte as f64 / total as f64 * 100.0) as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Pasta temporária com dados fictícios, apagada ao sair do teste
    struct Pasta(PathBuf);

    impl Pasta {
        fn nova() -> Self {
            static CONTADOR: AtomicUsize = AtomicUsize::new(0);
            let caminho = std::env::temp_dir().join(format!(
                "otimizaai-explorar-{}-{}",
                std::process::id(),
                CONTADOR.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&caminho).unwrap();
            Pasta(caminho)
        }

        fn arquivo(&self, relativo: &str, tamanho: usize) {
            let destino = self.0.join(relativo);
            fs::create_dir_all(destino.parent().unwrap()).unwrap();
            fs::write(destino, vec![b'x'; tamanho]).unwrap();
        }

        fn pasta(&self, relativo: &str) {
            fs::create_dir_all(self.0.join(relativo)).unwrap();
        }
    }

    impl Drop for Pasta {
        fn drop(&mut self) {
            // Devolve a permissão antes de apagar (teste de "Sem acesso")
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(self.0.join("fechada"), fs::Permissions::from_mode(0o755));
            }
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn varrer(pasta: &Pasta) -> Varredura {
        let mut v = Varredura::nova(&pasta.0, None).unwrap();
        let fim = v.executar(&AtomicBool::new(false), &mut |_| {});
        assert_eq!(fim, Fim::Concluida);
        v
    }

    fn entrada<'a>(nivel: &'a Nivel, nome: &str) -> &'a Entrada {
        nivel.entradas.iter().find(|e| e.nome == nome).unwrap_or_else(|| panic!("sem {nome}"))
    }

    #[test]
    fn soma_tamanhos_e_itens_e_ordena_do_maior_para_o_menor() {
        let pasta = Pasta::nova();
        pasta.arquivo("jogos/a.bin", 5000);
        pasta.arquivo("jogos/fase1/b.bin", 3000);
        pasta.arquivo("videos/c.mp4", 1000);
        pasta.arquivo("solto.txt", 200);
        let mut v = varrer(&pasta);

        let raiz = v.nivel(0).unwrap();

        assert_eq!(raiz.bytes, 9200);
        // 4 arquivos e 3 pastas (jogos, fase1, videos)
        assert_eq!(raiz.itens, 7);
        let nomes: Vec<&str> = raiz.entradas.iter().map(|e| e.nome.as_str()).collect();
        assert_eq!(nomes, ["jogos", "videos", "Arquivos soltos"]);
        assert_eq!(entrada(&raiz, "jogos").bytes, 8000);
        assert_eq!(entrada(&raiz, "jogos").situacao, Situacao::Completa);
        assert!((entrada(&raiz, "jogos").percentual - 86.9).abs() < 0.1);
        assert_eq!(entrada(&raiz, "Arquivos soltos").itens, 1);
        assert!(raiz.completo);
    }

    #[test]
    fn navega_para_dentro_da_pasta_com_trilha_e_pasta_mae() {
        let pasta = Pasta::nova();
        pasta.arquivo("a/b/c.bin", 10);
        let mut v = varrer(&pasta);
        let a = entrada(&v.nivel(0).unwrap(), "a").id.unwrap();
        let b = entrada(&v.nivel(a).unwrap(), "b").id.unwrap();

        let nivel_b = v.nivel(b).unwrap();

        assert_eq!(nivel_b.nome, "b");
        assert_eq!(nivel_b.pai, Some(a));
        let ultimos: Vec<(Option<usize>, &str)> =
            nivel_b.trilha.iter().rev().take(3).rev().map(|i| (i.id, i.nome.as_str())).collect();
        assert_eq!(ultimos[1..], [(Some(a), "a"), (Some(b), "b")]);
        // O degrau da pasta escolhida tem id 0; os de cima só mostram o caminho
        assert!(nivel_b.trilha.iter().any(|i| i.id == Some(0)));
        assert!(nivel_b.trilha.iter().take_while(|i| i.id != Some(0)).all(|i| i.id.is_none()));
        assert!(v.nivel(999).is_none());
    }

    #[test]
    fn pasta_vazia_tem_zero_itens_e_nenhuma_entrada() {
        let pasta = Pasta::nova();
        let mut v = varrer(&pasta);

        let raiz = v.nivel(0).unwrap();

        assert_eq!((raiz.bytes, raiz.itens), (0, 0));
        assert!(raiz.entradas.is_empty());
    }

    #[test]
    fn pasta_de_nuvem_nao_e_lida_e_aparece_como_nuvem() {
        let pasta = Pasta::nova();
        pasta.arquivo("OneDrive/foto.jpg", 9_999);
        pasta.arquivo("docs/a.txt", 100);
        let mut v = varrer(&pasta);

        let raiz = v.nivel(0).unwrap();

        let nuvem = entrada(&raiz, "OneDrive");
        assert_eq!(nuvem.situacao, Situacao::Nuvem);
        assert_eq!(nuvem.bytes, 0);
        assert_eq!(raiz.bytes, 100, "o conteúdo da nuvem não entra na soma");
        // Nem a pasta da nuvem tem filhos na lista: nada foi aberto
        assert!(v.nivel(nuvem.id.unwrap()).unwrap().entradas.is_empty());
        assert_eq!(v.progresso(0).ignoradas, 1);
    }

    #[test]
    fn escolher_a_propria_pasta_de_nuvem_e_recusado() {
        let pasta = Pasta::nova();
        pasta.arquivo("Dropbox/x.txt", 1);

        let erro = Varredura::nova(&pasta.0.join("Dropbox"), None).err().unwrap();

        assert_eq!(erro.tipo, "nuvem");
    }

    #[test]
    fn subpasta_dentro_de_pasta_de_nuvem_tambem_e_recusada() {
        let pasta = Pasta::nova();
        pasta.arquivo("OneDrive/sub/x.txt", 1);

        let erro = Varredura::nova(&pasta.0.join("OneDrive").join("sub"), None).err().unwrap();
        assert_eq!(erro.tipo, "nuvem");

        // Caminho no estilo Windows (fictício), mesmo conferido em outro sistema
        for caminho in [r"C:\Users\demo\OneDrive\Documentos", "/home/demo/Dropbox/Fotos"] {
            let erro = Varredura::nova(Path::new(caminho), None).err().unwrap();
            assert_eq!(erro.tipo, "nuvem", "{caminho}");
        }
    }

    #[test]
    fn pasta_inexistente_e_arquivo_dao_erro_sem_varrer() {
        let pasta = Pasta::nova();
        pasta.arquivo("arquivo.txt", 1);

        assert_eq!(Varredura::nova(&pasta.0.join("nao-existe"), None).err().unwrap().tipo, "inexistente");
        assert_eq!(Varredura::nova(&pasta.0.join("arquivo.txt"), None).err().unwrap().tipo, "leitura");
    }

    #[cfg(unix)]
    #[test]
    fn link_simbolico_nao_e_seguido() {
        let pasta = Pasta::nova();
        let fora = Pasta::nova();
        fora.arquivo("grande.bin", 50_000);
        pasta.arquivo("real/a.bin", 100);
        std::os::unix::fs::symlink(&fora.0, pasta.0.join("atalho-pasta")).unwrap();
        std::os::unix::fs::symlink(fora.0.join("grande.bin"), pasta.0.join("atalho-arquivo")).unwrap();
        let mut v = varrer(&pasta);

        let raiz = v.nivel(0).unwrap();

        assert_eq!(raiz.bytes, 100, "o que está atrás do link não entra");
        assert!(raiz.entradas.iter().all(|e| e.nome != "atalho-pasta"), "link não vira pasta");
        assert_eq!(v.progresso(0).ignoradas, 2);
    }

    #[cfg(unix)]
    #[test]
    fn pasta_sem_permissao_vira_sem_acesso_e_a_varredura_segue() {
        use std::os::unix::fs::PermissionsExt;
        let pasta = Pasta::nova();
        pasta.arquivo("fechada/segredo.txt", 500);
        pasta.arquivo("aberta/a.txt", 300);
        fs::set_permissions(pasta.0.join("fechada"), fs::Permissions::from_mode(0o000)).unwrap();
        // Quem roda como administrador lê qualquer pasta: o teste não prova nada nesse caso
        if fs::read_dir(pasta.0.join("fechada")).is_ok() {
            return;
        }
        let mut v = varrer(&pasta);

        let raiz = v.nivel(0).unwrap();

        assert_eq!(entrada(&raiz, "fechada").situacao, Situacao::SemAcesso);
        assert_eq!(entrada(&raiz, "aberta").bytes, 300);
        assert_eq!(raiz.bytes, 300);
        assert!(raiz.completo);
        assert_eq!(raiz.entradas.last().unwrap().nome, "fechada", "sem acesso vai para o fim");
    }

    #[cfg(unix)]
    #[test]
    fn pasta_raiz_sem_permissao_da_erro_sem_permissao() {
        use std::os::unix::fs::PermissionsExt;
        let pasta = Pasta::nova();
        pasta.pasta("fechada");
        fs::set_permissions(pasta.0.join("fechada"), fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(pasta.0.join("fechada")).is_ok() {
            return;
        }

        let erro = Varredura::nova(&pasta.0.join("fechada"), None).err().unwrap();

        assert_eq!(erro.tipo, "sem_permissao");
        assert!(erro.mensagem.contains("Sem permissão"));
    }

    /// Árvore com várias pastas de primeiro nível, para cancelar no meio
    fn pasta_com_varias_pastas() -> Pasta {
        let pasta = Pasta::nova();
        for (nome, tamanho) in [("a", 1000), ("b", 2000), ("c", 3000), ("d", 4000)] {
            pasta.arquivo(&format!("{nome}/x.bin"), tamanho);
            pasta.arquivo(&format!("{nome}/sub/y.bin"), tamanho / 2);
        }
        pasta
    }

    #[test]
    fn cancelar_para_no_meio_e_marca_o_resto_como_nao_analisado() {
        let pasta = pasta_com_varias_pastas();
        let mut v = Varredura::nova(&pasta.0, None).unwrap();
        v.intervalo_progresso = Duration::ZERO;
        let cancelar = AtomicBool::new(false);
        let mut avisos = 0;

        // Pede para cancelar no primeiro aviso de progresso (depois de ler a raiz)
        let fim = v.executar(&cancelar, &mut |_| {
            avisos += 1;
            cancelar.store(true, Ordering::Relaxed);
        });

        assert_eq!(fim, Fim::Cancelada);
        assert_eq!(avisos, 1);
        assert!(v.pode_continuar());
        let raiz = v.nivel(0).unwrap();
        assert!(!raiz.completo);
        // Nenhuma das pastas de primeiro nível foi lida ainda
        assert!(raiz.entradas.iter().all(|e| e.situacao == Situacao::NaoAnalisada));
    }

    #[test]
    fn cancelar_depois_de_ler_uma_pasta_deixa_ela_parcial_e_as_outras_nao_analisadas() {
        let pasta = pasta_com_varias_pastas();
        let mut v = Varredura::nova(&pasta.0, None).unwrap();
        v.intervalo_progresso = Duration::ZERO;
        let cancelar = AtomicBool::new(false);
        let mut avisos = 0;

        // Aviso 1: raiz lida. Aviso 2: a pasta "a" lida (a subpasta dela ainda não)
        v.executar(&cancelar, &mut |_| {
            avisos += 1;
            if avisos == 2 {
                cancelar.store(true, Ordering::Relaxed);
            }
        });

        let raiz = v.nivel(0).unwrap();
        assert_eq!(entrada(&raiz, "a").situacao, Situacao::Parcial);
        assert_eq!(entrada(&raiz, "a").bytes, 1000, "só o que foi lido: um mínimo");
        for nome in ["b", "c", "d"] {
            assert_eq!(entrada(&raiz, nome).situacao, Situacao::NaoAnalisada, "{nome}");
        }
        let nomes: Vec<&str> = raiz.entradas.iter().map(|e| e.nome.as_str()).collect();
        assert_eq!(nomes[0], "a", "lidas primeiro; não analisadas no fim");
    }

    #[test]
    fn continuar_termina_com_o_mesmo_resultado_de_uma_varredura_inteira() {
        let pasta = pasta_com_varias_pastas();
        let inteira = varrer(&pasta).nivel(0).unwrap();
        let mut v = Varredura::nova(&pasta.0, None).unwrap();
        v.intervalo_progresso = Duration::ZERO;
        let cancelar = AtomicBool::new(false);
        v.executar(&cancelar, &mut |_| cancelar.store(true, Ordering::Relaxed));
        assert!(v.pode_continuar());

        let fim = v.executar(&AtomicBool::new(false), &mut |_| {});

        assert_eq!(fim, Fim::Concluida);
        let retomada = v.nivel(0).unwrap();
        assert_eq!((retomada.bytes, retomada.itens), (inteira.bytes, inteira.itens));
        assert!(retomada.completo);
        assert!(!v.pode_continuar());
        assert!(retomada.entradas.iter().all(|e| e.situacao == Situacao::Completa));
    }

    #[test]
    fn cancelar_antes_de_comecar_nao_le_nada() {
        let pasta = pasta_com_varias_pastas();
        let mut v = Varredura::nova(&pasta.0, None).unwrap();

        let fim = v.executar(&AtomicBool::new(true), &mut |_| {});

        assert_eq!(fim, Fim::Cancelada);
        assert_eq!(v.itens(), 0);
    }

    #[test]
    fn progresso_lista_os_maiores_com_a_situacao_de_cada_um() {
        let pasta = pasta_com_varias_pastas();
        let mut v = Varredura::nova(&pasta.0, Some(100_000)).unwrap();
        v.intervalo_progresso = Duration::ZERO;
        let cancelar = AtomicBool::new(false);
        let mut ultimo = None;
        let mut avisos = 0;
        // Aviso 3: "a" inteira lida (a e a/sub); a pasta "b" é a próxima
        v.executar(&cancelar, &mut |p| {
            avisos += 1;
            ultimo = Some(p.clone());
            if avisos == 3 {
                cancelar.store(true, Ordering::Relaxed);
            }
        });

        let p = ultimo.unwrap();

        assert_eq!(p.maiores[0].nome, "a");
        assert_eq!(p.maiores[0].bytes, 1500);
        assert_eq!(p.maiores[0].situacao, SituacaoParcial::Concluida);
        assert!(p.maiores.iter().any(|m| m.nome == "b" && m.situacao == SituacaoParcial::NaFila));
        assert_eq!(p.bytes, 1500);
        // 1.500 de 100.000 bytes usados
        assert!((p.percentual.unwrap() - 1.5).abs() < 0.01);
        assert!(p.atual.ends_with("sub"));
    }

    #[test]
    fn percentual_nunca_passa_de_99_e_some_sem_disco_conhecido() {
        let pasta = Pasta::nova();
        pasta.arquivo("a.bin", 5000);
        let mut v = Varredura::nova(&pasta.0, Some(1000)).unwrap();
        v.executar(&AtomicBool::new(false), &mut |_| {});
        assert_eq!(v.progresso(0).percentual, Some(99.0));

        let mut sem_disco = Varredura::nova(&pasta.0, None).unwrap();
        sem_disco.executar(&AtomicBool::new(false), &mut |_| {});
        assert_eq!(sem_disco.progresso(0).percentual, None);
        let mut disco_zero = Varredura::nova(&pasta.0, Some(0)).unwrap();
        disco_zero.executar(&AtomicBool::new(false), &mut |_| {});
        assert_eq!(disco_zero.progresso(0).percentual, None);
    }

    #[test]
    fn caminho_de_cada_pasta_e_o_da_raiz_mais_os_nomes() {
        let pasta = Pasta::nova();
        pasta.arquivo("x/y/z.bin", 1);
        let mut v = varrer(&pasta);
        let x = entrada(&v.nivel(0).unwrap(), "x").id.unwrap();
        let y = entrada(&v.nivel(x).unwrap(), "y").id.unwrap();

        assert_eq!(v.caminho(y).unwrap(), pasta.0.join("x").join("y"));
        assert_eq!(v.caminho(0).unwrap(), pasta.0);
        assert!(v.caminho(77).is_none());
    }

    #[test]
    fn rotulos_do_caminho_mostram_o_disco_e_cada_pasta() {
        assert_eq!(rotulos_do_caminho(Path::new("/Users/demo")), ["Raiz", "Users", "demo"]);
        assert_eq!(rotulos_do_caminho(Path::new("/")), ["Raiz"]);
    }
}
