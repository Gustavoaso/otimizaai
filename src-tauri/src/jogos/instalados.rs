//! Jogos do catálogo instalados neste PC e jogo em execução (RN25). Só a Steam por enquanto: o
//! catálogo tem o código da Steam de cada jogo e nada da Epic. As funções leem pastas e arquivos
//! de texto do próprio usuário; nada é enviado.

use std::path::{Path, PathBuf};

/// Um jogo do catálogo achado numa biblioteca da Steam
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instalado {
    pub steam_app_id: u32,
    /// Pasta onde o jogo está instalado (`steamapps/common/<installdir>`)
    pub pasta: PathBuf,
}

/// Valor de uma chave `"chave"  "valor"` do formato de texto da Valve (VDF/ACF); `\\` vira `\`
pub fn valor_vdf(texto: &str, chave: &str) -> Option<String> {
    texto.lines().find_map(|linha| {
        let mut partes = linha.split('"').skip(1).step_by(2);
        let k = partes.next()?;
        let v = partes.next()?;
        k.eq_ignore_ascii_case(chave).then(|| v.replace("\\\\", "\\"))
    })
}

/// Todas as pastas `"path"` do `libraryfolders.vdf` (as bibliotecas extras da Steam)
pub fn bibliotecas_do_vdf(texto: &str) -> Vec<PathBuf> {
    texto
        .lines()
        .filter_map(|l| valor_vdf(l, "path"))
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .collect()
}

/// `installdir` vira nome de pasta: nada de separador, `..` ou vazio, para nunca sair de `common/`
fn pasta_segura(nome: &str) -> bool {
    !nome.trim().is_empty() && nome != "." && nome != ".." && !nome.contains(['/', '\\', ':'])
}

/// Procura, na pasta da Steam e nas suas bibliotecas, os jogos de `ids` que estão instalados
pub fn descobrir_steam(raiz: &Path, ids: &[u32]) -> Vec<Instalado> {
    let mut bibliotecas = vec![raiz.to_path_buf()];
    if let Ok(vdf) = std::fs::read_to_string(raiz.join("steamapps").join("libraryfolders.vdf")) {
        for b in bibliotecas_do_vdf(&vdf) {
            if !bibliotecas.contains(&b) {
                bibliotecas.push(b);
            }
        }
    }
    let mut achados: Vec<Instalado> = Vec::new();
    for id in ids {
        for b in &bibliotecas {
            let apps = b.join("steamapps");
            let Ok(acf) = std::fs::read_to_string(apps.join(format!("appmanifest_{id}.acf"))) else { continue };
            let Some(dir) = valor_vdf(&acf, "installdir").filter(|d| pasta_segura(d)) else { continue };
            achados.push(Instalado { steam_app_id: *id, pasta: apps.join("common").join(dir) });
            break;
        }
    }
    achados
}

/// Pasta da Steam no Windows. PREMISSA: instalação no caminho padrão (`Program Files (x86)\Steam`);
/// quem instalou em outro lugar não aparece como "detectado" (a tela segue funcionando sem o chip).
/// Fora do Windows não há detecção: o catálogo é de jogos de Windows
pub fn raiz_da_steam() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let base = std::env::var_os("ProgramFiles(x86)").or_else(|| std::env::var_os("ProgramFiles"))?;
    Some(PathBuf::from(base).join("Steam"))
}

fn normalizar(caminho: &str) -> String {
    caminho.replace('\\', "/").to_lowercase()
}

/// O executável `exe` está dentro de `pasta`? Sem diferenciar caixa nem `\` de `/`, e só em
/// subpasta de verdade (`/jogos/abc` não está em `/jogos/ab`)
pub fn dentro_da_pasta(exe: &str, pasta: &str) -> bool {
    let (exe, pasta) = (normalizar(exe), normalizar(pasta));
    let pasta = pasta.trim_end_matches('/');
    !pasta.is_empty() && exe.strip_prefix(pasta).is_some_and(|resto| resto.starts_with('/'))
}

/// Nomes dos executáveis em execução que estão na pasta do jogo (sem repetir). Nome que
/// começaria com `-` ou vazio é recusado: o nome vai como argumento do PresentMon
pub fn executaveis_do_jogo(processos: &[String], pasta: &str) -> Vec<String> {
    let mut nomes: Vec<String> = Vec::new();
    for exe in processos.iter().filter(|e| dentro_da_pasta(e, pasta)) {
        let Some(nome) = exe.rsplit(['/', '\\']).next().filter(|n| !n.is_empty() && !n.starts_with('-')) else { continue };
        if !nomes.iter().any(|n| n.eq_ignore_ascii_case(nome)) {
            nomes.push(nome.to_string());
        }
    }
    nomes
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACF: &str = "\"AppState\"\n{\n\t\"appid\"\t\t\"1245620\"\n\t\"installdir\"\t\t\"ELDEN RING\"\n}\n";
    const VDF: &str = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Biblioteca\"\n\t}\n}\n";

    fn pasta_temp(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("otimizaai-teste-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn le_valor_do_acf_e_desescapa_o_caminho() {
        assert_eq!(valor_vdf(ACF, "installdir").as_deref(), Some("ELDEN RING"));
        assert_eq!(valor_vdf(ACF, "INSTALLDIR").as_deref(), Some("ELDEN RING"));
        assert_eq!(valor_vdf(ACF, "nao-existe"), None);
        assert_eq!(valor_vdf("", "path"), None);
        assert_eq!(valor_vdf("\"path\"", "path"), None);
        assert_eq!(
            bibliotecas_do_vdf(VDF),
            vec![PathBuf::from("C:\\Program Files (x86)\\Steam"), PathBuf::from("D:\\Biblioteca")]
        );
    }

    #[test]
    fn acha_jogo_instalado_em_biblioteca_extra() {
        let raiz = pasta_temp("steam");
        let extra = pasta_temp("steam-extra");
        std::fs::create_dir_all(raiz.join("steamapps")).unwrap();
        std::fs::create_dir_all(extra.join("steamapps")).unwrap();
        let vdf = format!("\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\"\t\"{}\"\n}}\n}}\n", extra.display().to_string().replace('\\', "\\\\"));
        std::fs::write(raiz.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        std::fs::write(extra.join("steamapps/appmanifest_1245620.acf"), ACF).unwrap();
        std::fs::write(raiz.join("steamapps/appmanifest_271590.acf"), ACF.replace("ELDEN RING", "GTA V")).unwrap();
        let achados = descobrir_steam(&raiz, &[1_245_620, 271_590, 553_850]);
        assert_eq!(achados.len(), 2);
        assert_eq!(achados[0], Instalado { steam_app_id: 1_245_620, pasta: extra.join("steamapps/common/ELDEN RING") });
        assert_eq!(achados[1].pasta, raiz.join("steamapps/common/GTA V"));
        let _ = std::fs::remove_dir_all(&raiz);
        let _ = std::fs::remove_dir_all(&extra);
    }

    #[test]
    fn sem_steam_ou_com_installdir_perigoso_nao_acha_nada() {
        assert!(descobrir_steam(Path::new("/nao/existe/mesmo"), &[1_245_620]).is_empty());
        let raiz = pasta_temp("steam-ruim");
        std::fs::create_dir_all(raiz.join("steamapps")).unwrap();
        for ruim in ["..", "..\\\\..\\\\Windows", "a/b", ""] {
            std::fs::write(raiz.join("steamapps/appmanifest_1245620.acf"), ACF.replace("ELDEN RING", ruim)).unwrap();
            assert!(descobrir_steam(&raiz, &[1_245_620]).is_empty(), "installdir {ruim:?}");
        }
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn processo_dentro_da_pasta_do_jogo() {
        let pasta = "C:\\Steam\\steamapps\\common\\ELDEN RING";
        assert!(dentro_da_pasta("c:/steam/steamapps/common/elden ring/Game/eldenring.exe", pasta));
        assert!(!dentro_da_pasta("C:\\Steam\\steamapps\\common\\ELDEN RING 2\\x.exe", pasta));
        assert!(!dentro_da_pasta("C:\\Steam\\steamapps\\common\\ELDEN RING", pasta));
        assert!(!dentro_da_pasta("C:\\Windows\\explorer.exe", pasta));
        assert!(!dentro_da_pasta("C:\\x.exe", ""));
        assert!(dentro_da_pasta("/jogos/ab/x.exe", "/jogos/ab/"));
    }

    #[test]
    fn executaveis_sem_repeticao_e_sem_nome_perigoso() {
        let pasta = "C:\\Steam\\steamapps\\common\\ELDEN RING";
        let procs: Vec<String> = [
            "C:\\Steam\\steamapps\\common\\ELDEN RING\\Game\\eldenring.exe",
            "C:\\Steam\\steamapps\\common\\ELDEN RING\\Game\\ELDENRING.EXE",
            "C:\\Steam\\steamapps\\common\\ELDEN RING\\Game\\-perigo.exe",
            "C:\\Steam\\steamapps\\common\\ELDEN RING\\launcher.exe",
            "C:\\Windows\\explorer.exe",
        ]
        .map(String::from)
        .into();
        assert_eq!(executaveis_do_jogo(&procs, pasta), ["eldenring.exe", "launcher.exe"]);
        assert!(executaveis_do_jogo(&[], pasta).is_empty());
    }

    #[test]
    fn fora_do_windows_nao_ha_pasta_da_steam() {
        assert_eq!(raiz_da_steam().is_some(), cfg!(windows) && std::env::var_os("ProgramFiles(x86)").or_else(|| std::env::var_os("ProgramFiles")).is_some());
    }
}
