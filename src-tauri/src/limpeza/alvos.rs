//! Onde procurar, por sistema (RN23b.1). Lista fechada: nada aqui vem da tela.

use super::regras::{
    DIAS_DOWNLOADS, DIAS_LOGS, DIAS_RELATORIOS_FALHA, DIAS_TEMPORARIOS, extensao,
};
use super::tipos::Categoria;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum So {
    Windows,
    MacOs,
    Outro,
}

impl So {
    pub fn atual() -> So {
        match std::env::consts::OS {
            "windows" => So::Windows,
            "macos" => So::MacOs,
            _ => So::Outro,
        }
    }
}

/// Pastas do usuário que definem os alvos; quem monta é o comando (a partir do Tauri)
#[derive(Debug, Clone)]
pub struct Ambiente {
    pub so: So,
    pub home: PathBuf,
    pub downloads: PathBuf,
    /// Pasta de temporários do usuário (Windows: %TEMP%)
    pub temporarios: Option<PathBuf>,
    /// Windows: %LOCALAPPDATA%
    pub dados_locais: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    /// Cada entrada direta da pasta é um item
    Entradas,
    /// A própria pasta é o item
    PastaInteira,
}

#[derive(Debug, Clone)]
pub struct Alvo {
    pub categoria: Categoria,
    pub raiz: PathBuf,
    pub modo: Modo,
    /// Idade mínima, em dias (`mais de N dias`)
    pub dias: Option<u64>,
    /// Decide, pelo nome em minúsculas, se uma entrada direta entra (só no modo `Entradas`)
    pub filtro: fn(&str) -> bool,
}

fn qualquer(_: &str) -> bool {
    true
}

fn alvo(categoria: Categoria, raiz: PathBuf, modo: Modo, dias: Option<u64>) -> Alvo {
    Alvo { categoria, raiz, modo, dias, filtro: qualquer }
}

fn com_filtro(mut a: Alvo, filtro: fn(&str) -> bool) -> Alvo {
    a.filtro = filtro;
    a
}

// PREMISSA: as extensões de instalador e de documento. Confirmar com: dono
fn eh_instalador(nome: &str) -> bool {
    matches!(extensao(nome).as_deref(), Some("exe" | "msi" | "dmg" | "pkg"))
}

fn eh_documento(nome: &str) -> bool {
    matches!(
        extensao(nome).as_deref(),
        Some("pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "odt" | "ods" | "rtf")
    )
}

fn eh_miniatura(nome: &str) -> bool {
    nome.starts_with("thumbcache_") && nome.ends_with(".db")
}

/// Subpastas diretas de `pasta` cujo nome passa em `serve`
fn subpastas(pasta: &Path, serve: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(entradas) = std::fs::read_dir(pasta) else { return vec![] };
    let mut achadas: Vec<PathBuf> = entradas
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| serve(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    achadas.sort();
    achadas
}

fn eh_perfil_chromium(nome: &str) -> bool {
    nome == "Default" || nome.starts_with("Profile ")
}

/// Só as pastas de cache de cada perfil (nunca cookies, senhas ou histórico)
fn cache_chromium(user_data: &Path, saida: &mut Vec<Alvo>) {
    for perfil in subpastas(user_data, eh_perfil_chromium) {
        for cache in ["Cache", "Code Cache", "GPUCache"] {
            saida.push(alvo(Categoria::CacheNavegador, perfil.join(cache), Modo::PastaInteira, None));
        }
    }
}

fn cache_firefox(perfis: &Path, saida: &mut Vec<Alvo>) {
    for perfil in subpastas(perfis, |_| true) {
        saida.push(alvo(Categoria::CacheNavegador, perfil.join("cache2"), Modo::PastaInteira, None));
    }
}

// PREMISSA: os caminhos de cada sistema abaixo são os usuais de cada navegador e do sistema; não foram
// conferidos numa máquina real (D-041 manda conferir à mão). Pasta que não existe é ignorada.
// Confirmar com: dono
pub fn do_so(amb: &Ambiente) -> Vec<Alvo> {
    let mut a = vec![];
    match amb.so {
        So::Windows => {
            if let Some(temp) = &amb.temporarios {
                a.push(alvo(Categoria::TemporariosUsuario, temp.clone(), Modo::Entradas, Some(DIAS_TEMPORARIOS)));
            }
            if let Some(local) = &amb.dados_locais {
                cache_chromium(&local.join("Google").join("Chrome").join("User Data"), &mut a);
                cache_chromium(&local.join("Microsoft").join("Edge").join("User Data"), &mut a);
                cache_firefox(&local.join("Mozilla").join("Firefox").join("Profiles"), &mut a);
                for falha in [PathBuf::from("CrashDumps"), ["Microsoft", "Windows", "WER", "ReportArchive"].iter().collect()] {
                    a.push(alvo(Categoria::RelatoriosFalha, local.join(falha), Modo::Entradas, Some(DIAS_RELATORIOS_FALHA)));
                }
                // Cache por aplicativo: `<app>\Cache`, menos os navegadores acima e a pasta da Microsoft
                for app in subpastas(local, |n| !matches!(n, "Google" | "Microsoft" | "Mozilla" | "Temp")) {
                    a.push(alvo(Categoria::CachePorApp, app.join("Cache"), Modo::PastaInteira, None));
                }
                a.push(com_filtro(
                    alvo(
                        Categoria::Miniaturas,
                        local.join("Microsoft").join("Windows").join("Explorer"),
                        Modo::Entradas,
                        None,
                    ),
                    eh_miniatura,
                ));
            }
        }
        So::MacOs => {
            let caches = amb.home.join("Library").join("Caches");
            cache_chromium(&caches.join("Google").join("Chrome"), &mut a);
            cache_chromium(&caches.join("Microsoft Edge"), &mut a);
            cache_firefox(&caches.join("Firefox").join("Profiles"), &mut a);
            a.push(alvo(Categoria::CacheNavegador, caches.join("com.apple.Safari"), Modo::PastaInteira, None));
            a.push(alvo(
                Categoria::RelatoriosFalha,
                amb.home.join("Library").join("Logs").join("DiagnosticReports"),
                Modo::Entradas,
                Some(DIAS_RELATORIOS_FALHA),
            ));
            a.push(com_filtro(alvo(Categoria::CachePorApp, caches, Modo::Entradas, None), cache_de_app_do_mac));
            a.push(com_filtro(
                alvo(Categoria::Logs, amb.home.join("Library").join("Logs"), Modo::Entradas, Some(DIAS_LOGS)),
                |n| n != "diagnosticreports",
            ));
        }
        So::Outro => {}
    }
    // Temporários no macOS: TMPDIR fica em /private, que nunca entra (RN23b.2); sem alvo próprio
    a.push(com_filtro(
        alvo(Categoria::Instaladores, amb.downloads.clone(), Modo::Entradas, Some(DIAS_DOWNLOADS)),
        eh_instalador,
    ));
    a.push(com_filtro(
        alvo(Categoria::DocumentosAntigos, amb.downloads.clone(), Modo::Entradas, Some(DIAS_DOWNLOADS)),
        eh_documento,
    ));
    a
}

// PREMISSA: no macOS "cache por app" exclui os navegadores (já tratados) e os caches da Apple
// (com.apple.*), por segurança. Confirmar com: dono
fn cache_de_app_do_mac(nome: &str) -> bool {
    !(nome.starts_with("com.apple.") || matches!(nome, "google" | "microsoft edge" | "firefox"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpeza::regras::teste::Pasta;

    fn ambiente(so: So, p: &Pasta) -> Ambiente {
        Ambiente {
            so,
            home: p.0.join("home"),
            downloads: p.0.join("home").join("Downloads"),
            temporarios: Some(p.0.join("temp")),
            dados_locais: Some(p.0.join("local")),
        }
    }

    fn de(alvos: &[Alvo], c: Categoria) -> Vec<&Alvo> {
        alvos.iter().filter(|a| a.categoria == c).collect()
    }

    #[test]
    fn windows_tem_temporarios_com_7_dias_e_falhas_com_30() {
        let p = Pasta::nova("alvos-win");
        let alvos = do_so(&ambiente(So::Windows, &p));
        let temp = de(&alvos, Categoria::TemporariosUsuario);
        assert_eq!((temp.len(), temp[0].dias), (1, Some(7)));
        assert!(de(&alvos, Categoria::RelatoriosFalha).iter().all(|a| a.dias == Some(30)));
        assert_eq!(de(&alvos, Categoria::Miniaturas).len(), 1);
        assert!(de(&alvos, Categoria::Logs).is_empty());
    }

    #[test]
    fn macos_nao_tem_temporarios_nem_miniaturas() {
        let p = Pasta::nova("alvos-mac");
        let alvos = do_so(&ambiente(So::MacOs, &p));
        assert!(de(&alvos, Categoria::TemporariosUsuario).is_empty());
        assert!(de(&alvos, Categoria::Miniaturas).is_empty());
        assert_eq!(de(&alvos, Categoria::Logs)[0].dias, Some(30));
    }

    #[test]
    fn downloads_usam_90_dias_para_instaladores_e_documentos() {
        let p = Pasta::nova("alvos-down");
        for so in [So::Windows, So::MacOs] {
            let alvos = do_so(&ambiente(so, &p));
            for c in [Categoria::Instaladores, Categoria::DocumentosAntigos] {
                let a = de(&alvos, c);
                assert_eq!((a.len(), a[0].dias), (1, Some(90)), "{c:?}");
            }
        }
    }

    #[test]
    fn cache_de_navegador_so_das_pastas_de_cache_de_cada_perfil() {
        let p = Pasta::nova("alvos-cache");
        let dados = p.0.join("local").join("Google").join("Chrome").join("User Data");
        for perfil in ["Default", "Profile 2", "System Profile"] {
            std::fs::create_dir_all(dados.join(perfil)).unwrap();
        }
        let alvos = do_so(&ambiente(So::Windows, &p));
        let raizes: Vec<_> = de(&alvos, Categoria::CacheNavegador).iter().map(|a| a.raiz.clone()).collect();
        assert!(raizes.contains(&dados.join("Default").join("Cache")));
        assert!(raizes.contains(&dados.join("Profile 2").join("GPUCache")));
        assert!(raizes.iter().all(|r| !r.starts_with(dados.join("System Profile"))));
        // Nunca cookies, senhas ou histórico
        let nomes = ["Cookies", "Login Data", "History", "Network"];
        assert!(raizes.iter().all(|r| !nomes.contains(&r.file_name().unwrap().to_str().unwrap())));
    }

    #[test]
    fn filtros_de_nome() {
        assert!(eh_instalador("setup.exe") && eh_instalador("app.dmg") && eh_instalador("a.pkg"));
        assert!(!eh_instalador("setup.zip") && !eh_instalador("exe"));
        assert!(eh_documento("contrato.pdf") && !eh_documento("setup.exe") && !eh_documento("foto.jpg"));
        assert!(eh_miniatura("thumbcache_256.db") && !eh_miniatura("outro.db"));
        assert!(!cache_de_app_do_mac("com.apple.safari") && cache_de_app_do_mac("com.exemplo.app"));
    }
}
