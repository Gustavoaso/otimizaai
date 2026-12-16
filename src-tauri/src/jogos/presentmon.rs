//! PresentMon empacotado (D-050): onde está, se é o binário certo (SHA-256) e com quais
//! argumentos roda. A lista de argumentos é fechada (D-035): a tela nunca manda argumento.

use super::sha256::sha256_hex;
use serde::Serialize;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const VERSAO: &str = "2.6.1";

/// SHA-256 de `PresentMon-2.6.1-x64.exe`, da página oficial de releases da Intel
/// (github.com/GameTechDev/PresentMon/releases/tag/v2.6.1). Conferido baixando o arquivo.
/// O mesmo valor está em `scripts/baixar-presentmon.sh`; um teste confere que os dois batem
pub const SHA256_ESPERADO: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";

pub const NOME_EXE: &str = "PresentMon.exe";

/// Nome da sessão de rastreamento do Windows: só a do app, para não tocar na de outro programa
const SESSAO: &str = "OtimizaAi";

/// PREMISSA: 60 s por medição (quadro aprovado); confirmar com: dono
pub const DURACAO_S: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    Ok,
    /// O arquivo não está na pasta do app (um antivírus pode tê-lo removido)
    Ausente,
    /// O arquivo existe, mas não é o PresentMon esperado
    Divergente,
    Ilegivel,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusPresentMon {
    pub situacao: Situacao,
    pub versao: &'static str,
}

/// Pastas onde o recurso pode estar, em ordem. PREMISSA: o Tauri copia `recursos/presentmon/*`
/// para `presentmon/` dentro da pasta de recursos; a segunda opção cobre o caso de manter o
/// caminho de origem. Conferir no instalador do Windows
pub fn candidatos(pasta_de_recursos: &Path) -> [PathBuf; 2] {
    [
        pasta_de_recursos.join("presentmon").join(NOME_EXE),
        pasta_de_recursos.join("recursos").join("presentmon").join(NOME_EXE),
    ]
}

/// Confere o arquivo: existe, é legível e tem o SHA-256 esperado
pub fn verificar(caminho: &Path, esperado: &str) -> Situacao {
    if !caminho.is_file() {
        return Situacao::Ausente;
    }
    match std::fs::read(caminho) {
        Ok(bytes) if sha256_hex(&bytes).eq_ignore_ascii_case(esperado) => Situacao::Ok,
        Ok(_) => Situacao::Divergente,
        Err(_) => Situacao::Ilegivel,
    }
}

/// Acha e confere o PresentMon. Devolve o caminho só se for o arquivo certo
pub fn localizar(pasta_de_recursos: &Path) -> (Situacao, Option<PathBuf>) {
    let mut pior = Situacao::Ausente;
    for c in candidatos(pasta_de_recursos) {
        match verificar(&c, SHA256_ESPERADO) {
            Situacao::Ok => return (Situacao::Ok, Some(c)),
            Situacao::Ausente => {}
            outra => pior = outra,
        }
    }
    (pior, None)
}

/// Argumentos do PresentMon, sempre os mesmos: só mudam os nomes dos executáveis do jogo (lidos
/// dos processos, nunca da tela) e o arquivo de saída. Documentação: README-ConsoleApplication.md
/// do PresentMon 2.6.1
pub fn argumentos(executaveis: &[String], saida: &Path, duracao_s: u32) -> Vec<OsString> {
    let mut a: Vec<OsString> = Vec::new();
    for exe in executaveis {
        a.push("--process_name".into());
        a.push(exe.into());
    }
    a.push("--output_file".into());
    a.push(saida.into());
    a.push("--timed".into());
    a.push(duracao_s.to_string().into());
    for fixo in [
        "--terminate_after_timed",
        "--terminate_on_proc_exit",
        "--no_console_stats",
        "--stop_existing_session",
        "--session_name",
        SESSAO,
    ] {
        a.push(fixo.into());
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_temp(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("otimizaai-pm-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn hash_do_codigo_e_o_mesmo_do_script() {
        for script in [include_str!("../../../scripts/baixar-presentmon.sh"), include_str!("../../../scripts/baixar-presentmon.ps1")] {
            assert!(script.contains(SHA256_ESPERADO), "script com hash diferente do código");
            assert!(script.contains(VERSAO));
        }
        assert_eq!(SHA256_ESPERADO.len(), 64);
        assert!(SHA256_ESPERADO.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn verificar_ausente_ok_e_divergente() {
        let pasta = pasta_temp("verificar");
        let arquivo = pasta.join("x.exe");
        assert_eq!(verificar(&arquivo, SHA256_ESPERADO), Situacao::Ausente);
        std::fs::write(&arquivo, b"abc").unwrap();
        let hash_abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(verificar(&arquivo, hash_abc), Situacao::Ok);
        assert_eq!(verificar(&arquivo, &hash_abc.to_uppercase()), Situacao::Ok);
        assert_eq!(verificar(&arquivo, SHA256_ESPERADO), Situacao::Divergente);
        assert_eq!(verificar(&arquivo, ""), Situacao::Divergente);
        // Uma pasta no lugar do arquivo não é o arquivo
        assert_eq!(verificar(&pasta, hash_abc), Situacao::Ausente);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn localizar_diz_o_que_aconteceu_com_o_arquivo() {
        let pasta = pasta_temp("localizar");
        assert_eq!(localizar(&pasta), (Situacao::Ausente, None));
        std::fs::create_dir_all(pasta.join("presentmon")).unwrap();
        std::fs::write(pasta.join("presentmon").join(NOME_EXE), b"troca").unwrap();
        assert_eq!(localizar(&pasta), (Situacao::Divergente, None));
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn argumentos_sao_a_lista_fechada() {
        let a: Vec<String> = argumentos(&["jogo.exe".into(), "outro.exe".into()], Path::new("C:\\t\\saida.csv"), 60)
            .iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            a,
            [
                "--process_name", "jogo.exe", "--process_name", "outro.exe", "--output_file", "C:\\t\\saida.csv", "--timed", "60",
                "--terminate_after_timed", "--terminate_on_proc_exit", "--no_console_stats", "--stop_existing_session", "--session_name",
                "OtimizaAi"
            ]
        );
    }
}
