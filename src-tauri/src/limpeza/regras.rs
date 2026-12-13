//! Regras fixas da Limpeza: o que nunca entra (RN23b.2) e a medição de um item sem seguir links.

use crate::explorar::nuvem::eh_pasta_de_nuvem;
use std::fs::Metadata;
use std::path::{Component, Path};
use std::time::UNIX_EPOCH;

pub const SEGUNDOS_POR_DIA: i64 = 86_400;

// PREMISSA: 7, 30 e 90 dias (RN23b.1). Confirmar com: dono
pub const DIAS_TEMPORARIOS: u64 = 7;
pub const DIAS_RELATORIOS_FALHA: u64 = 30;
pub const DIAS_LOGS: u64 = 30;
pub const DIAS_DOWNLOADS: u64 = 90;

/// Primeira pasta abaixo da raiz que nunca entra (RN23b.2), em minúsculas. Vale só para o primeiro
/// componente do caminho: `~/Library` não é `/Library`.
pub const RAIZES_SISTEMA: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "system volume information",
    "system",
    "library",
    "usr",
    "private",
    "applications",
];

const EXTENSOES_CHAVES: &[&str] = &["pem", "key", "pfx", "p12", "kdbx"];
// PREMISSA: fotos e vídeos reconhecidos pela extensão (RN23b.2)
const EXTENSOES_MIDIA: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "heic", "heif", "tif", "tiff", "bmp", "webp", "raw", "cr2", "nef", "arw",
    "dng", "mp4", "mov", "mkv", "avi", "m4v", "wmv", "webm",
];

pub fn extensao(nome: &str) -> Option<String> {
    let (base, ext) = nome.rsplit_once('.')?;
    (!base.is_empty()).then(|| ext.to_lowercase())
}

/// Motivo de um nome (de pasta ou arquivo) nunca entrar, ou `None`
pub fn nome_proibido(nome: &str) -> Option<&'static str> {
    let minusculo = nome.to_lowercase();
    if minusculo == ".git" {
        return Some("Repositório git");
    }
    if minusculo == ".ssh" || minusculo == ".gnupg" {
        return Some("Chaves e cofres");
    }
    // Windows pode entregar o caminho inteiro num componente só, separado por barra invertida
    if minusculo.split('\\').any(eh_pasta_de_nuvem) {
        return Some("Pasta de nuvem");
    }
    match extensao(&minusculo) {
        Some(e) if EXTENSOES_CHAVES.contains(&e.as_str()) => Some("Chaves e cofres"),
        Some(e) if EXTENSOES_MIDIA.contains(&e.as_str()) => Some("Foto ou vídeo"),
        _ => None,
    }
}

/// RN23b.2 sobre o caminho: pasta de sistema na raiz e qualquer componente proibido
pub fn nunca_entra(caminho: &Path, raizes_sistema: &[&str]) -> Option<&'static str> {
    let mut primeiro = true;
    for componente in caminho.components() {
        if let Component::Normal(nome) = componente {
            let nome = nome.to_string_lossy();
            if primeiro && raizes_sistema.contains(&nome.to_lowercase().as_str()) {
                return Some("Pasta do sistema");
            }
            primeiro = false;
            if let Some(motivo) = nome_proibido(&nome) {
                return Some(motivo);
            }
        }
    }
    None
}

/// Link simbólico ou junção (no Windows uma junção é um ponto de reanálise)
pub fn eh_link(metadados: &Metadata) -> bool {
    if metadados.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const PONTO_DE_REANALISE: u32 = 0x400;
        if metadados.file_attributes() & PONTO_DE_REANALISE != 0 {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Medida {
    pub bytes: u64,
    /// Modificação mais recente do item e de tudo dentro dele, em segundos
    pub modificado_em: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recusa {
    Proibido(&'static str),
    Link,
    SemAcesso,
}

impl Recusa {
    pub fn texto(self) -> String {
        match self {
            Recusa::Proibido(m) => format!("{m}: não entra na limpeza"),
            Recusa::Link => "Contém um link ou atalho de pasta, que a limpeza não segue".into(),
            Recusa::SemAcesso => "Sem permissão para ler".into(),
        }
    }
}

fn segundos(metadados: &Metadata) -> i64 {
    metadados
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Soma o tamanho e acha a modificação mais recente, sem seguir links. Qualquer link, nome
/// proibido ou pasta ilegível dentro do item recusa o item inteiro: apagar só parte dele não
/// é uma opção, e o erro vai para o lado seguro.
pub fn medir(caminho: &Path) -> Result<Medida, Recusa> {
    let mut pilha = vec![caminho.to_path_buf()];
    let mut medida = Medida { bytes: 0, modificado_em: 0 };
    while let Some(atual) = pilha.pop() {
        let metadados = std::fs::symlink_metadata(&atual).map_err(|_| Recusa::SemAcesso)?;
        if eh_link(&metadados) {
            return Err(Recusa::Link);
        }
        if let Some(nome) = atual.file_name() {
            if let Some(motivo) = nome_proibido(&nome.to_string_lossy()) {
                return Err(Recusa::Proibido(motivo));
            }
        }
        medida.modificado_em = medida.modificado_em.max(segundos(&metadados));
        if metadados.is_dir() {
            for entrada in std::fs::read_dir(&atual).map_err(|_| Recusa::SemAcesso)? {
                pilha.push(entrada.map_err(|_| Recusa::SemAcesso)?.path());
            }
        } else {
            medida.bytes += metadados.len();
        }
    }
    Ok(medida)
}

#[cfg(test)]
pub mod teste {
    use std::path::PathBuf;

    /// Pasta temporária com dados fictícios, apagada ao sair de escopo
    pub struct Pasta(pub PathBuf);

    impl Pasta {
        pub fn nova(rotulo: &str) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static N: AtomicU32 = AtomicU32::new(0);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let caminho = std::env::temp_dir().join(format!(
                "otimizaai-limpeza-{rotulo}-{}-{nanos}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            std::fs::create_dir_all(&caminho).unwrap();
            Pasta(caminho)
        }

        pub fn arquivo(&self, relativo: &str, bytes: usize) -> PathBuf {
            let caminho = self.0.join(relativo);
            std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            std::fs::write(&caminho, vec![b'x'; bytes]).unwrap();
            caminho
        }
    }

    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Dá ao arquivo ou pasta uma data de modificação `dias` dias antes de `agora` (mais `extra_s`)
    pub fn envelhecer(caminho: &std::path::Path, agora: i64, dias: u64, extra_s: i64) {
        let alvo = agora - dias as i64 * super::SEGUNDOS_POR_DIA - extra_s;
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(alvo as u64);
        let arquivo = std::fs::File::options().read(true).open(caminho).unwrap();
        arquivo.set_modified(t).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::teste::Pasta;
    use super::*;

    fn proibido(caminho: &str) -> bool {
        nunca_entra(Path::new(caminho), RAIZES_SISTEMA).is_some()
    }

    #[test]
    fn pastas_de_sistema_na_raiz_nunca_entram() {
        for c in ["/System/Library/x", "/Library/Caches/x", "/usr/share/x", "/private/var/x", "/Applications/App.app"] {
            assert!(proibido(c), "{c}");
        }
        assert!(proibido("/windows/Temp/a.tmp"));
        assert!(proibido("/Program Files (x86)/App"));
        // Só o primeiro componente é o sistema: a Library do usuário não é a do sistema
        assert!(!proibido("/Users/demo/Library/Caches/app"));
        assert!(!proibido("/home/demo/usr/x"));
    }

    #[test]
    fn git_chaves_midia_e_nuvem_em_qualquer_componente() {
        for c in [
            "/home/demo/projeto/.git/objects/ab",
            "/home/demo/.ssh/id_rsa",
            "/home/demo/.gnupg/pubring",
            "/home/demo/Downloads/cert.pem",
            "/home/demo/Downloads/chave.KEY",
            "/home/demo/Downloads/a.pfx",
            "/home/demo/Downloads/a.p12",
            "/home/demo/Downloads/cofre.kdbx",
            "/home/demo/Downloads/foto.JPG",
            "/home/demo/Downloads/filme.mp4",
            "/home/demo/OneDrive/Downloads/a.txt",
            "/home/demo/Dropbox/x/y/z.txt",
            "/Users/demo/Library/CloudStorage/GoogleDrive-a/x.txt",
        ] {
            assert!(proibido(c), "{c}");
        }
        for c in ["/home/demo/Downloads/relatorio.pdf", "/home/demo/Downloads/instalador.exe", "/home/demo/.gitignore"] {
            assert!(!proibido(c), "{c}");
        }
    }

    #[test]
    fn extensao_ignora_arquivo_oculto_sem_extensao() {
        assert_eq!(extensao(".key"), None);
        assert_eq!(extensao("a.PEM").as_deref(), Some("pem"));
        assert_eq!(extensao("sem"), None);
    }

    #[test]
    fn medir_soma_o_tamanho_e_acha_a_data_mais_recente() {
        let p = Pasta::nova("medir");
        p.arquivo("c/a.bin", 100);
        let b = p.arquivo("c/sub/b.bin", 50);
        teste::envelhecer(&b, 2_000_000_000, 0, 0);
        let medida = medir(&p.0.join("c")).unwrap();
        assert_eq!(medida.bytes, 150);
        assert!(medida.modificado_em > 1_700_000_000, "o arquivo novo é o mais recente");
    }

    #[test]
    fn medir_recusa_pasta_com_nome_proibido_dentro() {
        let p = Pasta::nova("medir-proibido");
        p.arquivo("c/a.bin", 10);
        p.arquivo("c/.git/HEAD", 1);
        assert_eq!(medir(&p.0.join("c")), Err(Recusa::Proibido("Repositório git")));
        p.arquivo("d/foto.png", 1);
        assert!(matches!(medir(&p.0.join("d")), Err(Recusa::Proibido(_))));
    }

    #[cfg(unix)]
    #[test]
    fn medir_nao_segue_link_e_recusa() {
        let p = Pasta::nova("medir-link");
        let fora = p.arquivo("fora/grande.bin", 1000);
        p.arquivo("c/a.bin", 10);
        std::os::unix::fs::symlink(&fora, p.0.join("c/atalho")).unwrap();
        assert_eq!(medir(&p.0.join("c")), Err(Recusa::Link));
        // O próprio item sendo um link também recusa
        std::os::unix::fs::symlink(p.0.join("fora"), p.0.join("l")).unwrap();
        assert_eq!(medir(&p.0.join("l")), Err(Recusa::Link));
    }

    #[test]
    fn medir_caminho_inexistente_e_sem_acesso() {
        let p = Pasta::nova("medir-nada");
        assert_eq!(medir(&p.0.join("nao-existe")), Err(Recusa::SemAcesso));
    }
}
