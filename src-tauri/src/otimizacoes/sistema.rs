//! Código por sistema operacional: o único lugar que toca no registro do Windows, no `defaults` e
//! nos LaunchAgents do macOS. Fica fino de propósito; a regra está em `ajustes` e `inicializacao`.
//! Windows: HKEY_CURRENT_USER apenas (sem administrador, RN24a). macOS: preferências e pasta do usuário.

use super::ajustes::{Local, Sistema};
use super::inicializacao::{AppInicio, Inicializacao};
use super::tipos::Valor;
use std::path::Path;
#[cfg(any(test, target_os = "macos"))]
use std::path::PathBuf;

pub fn do_sistema() -> Box<dyn Sistema> {
    #[cfg(windows)]
    return Box::new(windows::SistemaWindows);
    #[cfg(target_os = "macos")]
    return Box::new(SistemaMac);
    #[cfg(not(any(windows, target_os = "macos")))]
    return Box::new(SistemaIndisponivel);
}

pub fn inicializacao_do_sistema(home: &Path) -> Box<dyn Inicializacao> {
    #[cfg(windows)]
    return {
        let _ = home;
        Box::new(windows::InicializacaoWindows)
    };
    #[cfg(target_os = "macos")]
    return Box::new(InicializacaoLaunchAgents { pasta: home.join("Library").join("LaunchAgents") });
    #[cfg(not(any(windows, target_os = "macos")))]
    return {
        let _ = home;
        Box::new(SistemaIndisponivel)
    };
}

/// Linux e outros: existe só para o projeto compilar; nenhum ajuste existe nestes sistemas
#[cfg(not(any(windows, target_os = "macos")))]
pub struct SistemaIndisponivel;

#[cfg(not(any(windows, target_os = "macos")))]
impl Sistema for SistemaIndisponivel {
    fn ler(&self, _: &Local) -> Result<Option<Valor>, String> {
        Err("Ajustes não existem neste sistema.".into())
    }
    fn escrever(&self, _: &Local, _: Option<Valor>) -> Result<(), String> {
        Err("Ajustes não existem neste sistema.".into())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Inicializacao for SistemaIndisponivel {
    fn listar(&self) -> Result<Vec<AppInicio>, String> {
        Ok(vec![])
    }
    fn definir(&self, _: &str, _: bool) -> Result<(), String> {
        Err("Apps de inicialização não existem neste sistema.".into())
    }
}

// ---- macOS: `defaults` ----
// Compilam em todos os sistemas para os testes de interpretação rodarem no Linux; só o macOS usa.

/// Interpreta a saída de `defaults read`: `None` = a chave não existe
#[cfg(any(test, target_os = "macos"))]
fn interpretar_defaults(sucesso: bool, saida: &str, erro: &str) -> Result<Option<Valor>, String> {
    if !sucesso {
        // PREMISSA: chave ausente aparece como "does not exist" na saída de erro do `defaults`
        return if erro.contains("does not exist") { Ok(None) } else { Err(format!("defaults recusou a leitura: {}", erro.trim())) };
    }
    match saida.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" => Ok(Some(Valor::Booleano(true))),
        "0" | "false" | "no" => Ok(Some(Valor::Booleano(false))),
        outro => Err(format!("Valor inesperado em uma preferência do sistema: {outro}")),
    }
}

#[cfg(target_os = "macos")]
pub struct SistemaMac;

#[cfg(target_os = "macos")]
impl Sistema for SistemaMac {
    fn ler(&self, local: &Local) -> Result<Option<Valor>, String> {
        let Local::Defaults { dominio, chave } = local else { return Err("Ajuste que não é do macOS.".into()) };
        let s = std::process::Command::new("defaults").args(["read", dominio, chave]).output().map_err(|e| e.to_string())?;
        interpretar_defaults(s.status.success(), &String::from_utf8_lossy(&s.stdout), &String::from_utf8_lossy(&s.stderr))
    }

    fn escrever(&self, local: &Local, valor: Option<Valor>) -> Result<(), String> {
        let Local::Defaults { dominio, chave } = local else { return Err("Ajuste que não é do macOS.".into()) };
        let saida = match valor {
            Some(Valor::Booleano(b)) => std::process::Command::new("defaults")
                .args(["write", dominio, chave, "-bool", if b { "true" } else { "false" }])
                .output(),
            Some(Valor::Numero(_)) => return Err("Valor numérico não existe nas preferências do macOS.".into()),
            None => std::process::Command::new("defaults").args(["delete", dominio, chave]).output(),
        }
        .map_err(|e| e.to_string())?;
        let erro = String::from_utf8_lossy(&saida.stderr);
        // Apagar o que já não existe não é erro (o Desfazer pode rodar depois de alguém limpar)
        if !saida.status.success() && !(valor.is_none() && erro.contains("does not exist")) {
            return Err(format!("defaults recusou a escrita: {}", erro.trim()));
        }
        if *dominio == "com.apple.dock" {
            // PREMISSA: o Dock só relê a preferência ao reiniciar; falhar aqui não desfaz a escrita
            let _ = std::process::Command::new("killall").arg("Dock").output();
        }
        Ok(())
    }
}

// ---- macOS: LaunchAgents do usuário ----

const SUFIXO_DESLIGADO: &str = ".plist.desligado-otimizaai";

/// Primeiro texto de `Program` ou de `ProgramArguments` num plist em XML. Plist binário: `None`
#[cfg(any(test, target_os = "macos"))]
fn comando_do_plist(texto: &str) -> Option<String> {
    let depois_da_chave = |chave: &str| texto.find(&format!("<key>{chave}</key>")).map(|i| &texto[i + chave.len() + 11..]);
    let primeiro_texto = |trecho: &str| {
        let i = trecho.find("<string>")? + 8;
        let f = trecho[i..].find("</string>")?;
        Some(trecho[i..i + f].trim().to_string())
    };
    depois_da_chave("Program").and_then(primeiro_texto).or_else(|| depois_da_chave("ProgramArguments").and_then(primeiro_texto))
}

/// LaunchAgents do usuário. Desligar = renomear `x.plist` para `x.plist.desligado-otimizaai`:
/// o launchd só carrega `*.plist`, e o arquivo continua lá para ligar de novo. O app que já está
/// rodando não é fechado; deixa de iniciar no próximo login.
// PREMISSA: renomear o plist basta para não iniciar no próximo login (sem `launchctl`, D-044)
#[cfg(any(test, target_os = "macos"))]
pub struct InicializacaoLaunchAgents {
    pub pasta: PathBuf,
}

#[cfg(any(test, target_os = "macos"))]
impl Inicializacao for InicializacaoLaunchAgents {
    fn listar(&self) -> Result<Vec<AppInicio>, String> {
        let entradas = match std::fs::read_dir(&self.pasta) {
            Ok(e) => e,
            // Sem a pasta: nenhum app inicia por aqui
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(format!("Não foi possível ler os LaunchAgents: {e}")),
        };
        let mut apps = Vec::new();
        for entrada in entradas.flatten() {
            let nome_arquivo = entrada.file_name().to_string_lossy().into_owned();
            let (id, ativo) = if let Some(id) = nome_arquivo.strip_suffix(SUFIXO_DESLIGADO) {
                (id.to_string(), false)
            } else if let Some(id) = nome_arquivo.strip_suffix(".plist") {
                (id.to_string(), true)
            } else {
                continue;
            };
            // Link simbólico fica de fora: renomear mexeria em outro lugar
            if entrada.file_type().map(|t| !t.is_file()).unwrap_or(true) || id.is_empty() {
                continue;
            }
            let comando = std::fs::read_to_string(entrada.path()).ok().and_then(|t| comando_do_plist(&t)).unwrap_or_default();
            apps.push(AppInicio { nome: id.clone(), id, comando, origem: "LaunchAgents do usuário".into(), ativo });
        }
        Ok(apps)
    }

    fn definir(&self, id: &str, ativo: bool) -> Result<(), String> {
        // O id vem da lista, mas confere de novo: nada de separador de pasta
        if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err("Identificador inválido.".into());
        }
        let ligado = self.pasta.join(format!("{id}.plist"));
        let desligado = self.pasta.join(format!("{id}{SUFIXO_DESLIGADO}"));
        let (de, para) = if ativo { (&desligado, &ligado) } else { (&ligado, &desligado) };
        if std::fs::symlink_metadata(de).is_err() {
            // Já no estado pedido (ou sumiu)
            return if std::fs::symlink_metadata(para).is_ok() { Ok(()) } else { Err("O item não existe mais.".into()) };
        }
        // Nunca sobrescreve um arquivo que apareceu no destino
        if std::fs::symlink_metadata(para).is_ok() {
            return Err("Já existe um arquivo com o nome de destino.".into());
        }
        std::fs::rename(de, para).map_err(|e| format!("Não foi possível alterar o item: {e}"))
    }
}

// ---- Windows: registro do usuário ----

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_registry::{CURRENT_USER, Key};

    const NAO_ENCONTRADO: i32 = 0x8007_0002_u32 as i32;
    const CAMINHO_RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    // PREMISSA: os apps desligados ficam guardados nesta chave do próprio app, no registro do
    // usuário, até serem ligados de novo (não usa a chave StartupApproved, que não conferimos)
    const CAMINHO_DESLIGADOS: &str = "Software\\OtimizaAi\\InicializacaoDesligada";

    fn nao_existe(e: &windows_registry::Result<()>) -> bool {
        matches!(e, Err(e) if e.code().0 == NAO_ENCONTRADO)
    }

    pub struct SistemaWindows;

    impl Sistema for SistemaWindows {
        fn ler(&self, local: &Local) -> Result<Option<Valor>, String> {
            let Local::Registro { caminho, nome } = local else { return Err("Ajuste que não é do Windows.".into()) };
            let chave = match CURRENT_USER.open(caminho) {
                Ok(c) => c,
                Err(e) if e.code().0 == NAO_ENCONTRADO => return Ok(None),
                Err(e) => return Err(e.message()),
            };
            match chave.get_u32(nome) {
                Ok(v) => Ok(Some(Valor::Numero(v as i64))),
                Err(e) if e.code().0 == NAO_ENCONTRADO => Ok(None),
                Err(e) => Err(e.message()),
            }
        }

        fn escrever(&self, local: &Local, valor: Option<Valor>) -> Result<(), String> {
            let Local::Registro { caminho, nome } = local else { return Err("Ajuste que não é do Windows.".into()) };
            match valor {
                Some(Valor::Numero(n)) => {
                    let n = u32::try_from(n).map_err(|_| "Valor fora do intervalo do registro.".to_string())?;
                    CURRENT_USER.create(caminho).and_then(|c| c.set_u32(nome, n)).map_err(|e| e.message())
                }
                Some(Valor::Booleano(_)) => Err("Valor booleano não existe no registro do Windows.".into()),
                None => match CURRENT_USER.open(caminho) {
                    Ok(c) => {
                        let r = c.remove_value(nome);
                        if nao_existe(&r) { Ok(()) } else { r.map_err(|e| e.message()) }
                    }
                    Err(e) if e.code().0 == NAO_ENCONTRADO => Ok(()),
                    Err(e) => Err(e.message()),
                },
            }
        }
    }

    pub struct InicializacaoWindows;

    fn nomes(chave: &Key) -> Result<Vec<(String, String)>, String> {
        let valores = chave.values().map_err(|e| e.message())?;
        // Valor que não é texto (ou ilegível) fica fora da lista: não dá para mostrar nem mover com segurança
        Ok(valores.filter_map(|(nome, v)| String::try_from(v).ok().map(|t| (nome, t))).collect())
    }

    fn ler_chave(caminho: &str) -> Result<Vec<(String, String)>, String> {
        match CURRENT_USER.open(caminho) {
            Ok(c) => nomes(&c),
            Err(e) if e.code().0 == NAO_ENCONTRADO => Ok(vec![]),
            Err(e) => Err(e.message()),
        }
    }

    impl Inicializacao for InicializacaoWindows {
        fn listar(&self) -> Result<Vec<AppInicio>, String> {
            let ativos = ler_chave(CAMINHO_RUN)?;
            let desligados = ler_chave(CAMINHO_DESLIGADOS)?;
            let mut apps: Vec<AppInicio> = ativos
                .iter()
                .map(|(n, c)| AppInicio { id: n.clone(), nome: n.clone(), comando: c.clone(), origem: "Registro do usuário".into(), ativo: true })
                .collect();
            // Se o próprio app voltou a se registrar, vale o ativo
            for (n, c) in desligados {
                if !apps.iter().any(|a| a.id == n) {
                    apps.push(AppInicio { id: n.clone(), nome: n, comando: c, origem: "Registro do usuário".into(), ativo: false });
                }
            }
            Ok(apps)
        }

        fn definir(&self, id: &str, ativo: bool) -> Result<(), String> {
            let (de, para) = if ativo { (CAMINHO_DESLIGADOS, CAMINHO_RUN) } else { (CAMINHO_RUN, CAMINHO_DESLIGADOS) };
            // Idempotente como no macOS: se já está no estado pedido (ou sumiu), é sucesso
            let origem = match CURRENT_USER.options().read().write().open(de) {
                Ok(o) => o,
                Err(e) if e.code().0 == NAO_ENCONTRADO => return Ok(()),
                Err(e) => return Err(e.message()),
            };
            // Copia com o mesmo tipo (texto ou texto expansível) antes de apagar o original
            let valor = match origem.get_value(id) {
                Ok(v) => v,
                Err(e) if e.code().0 == NAO_ENCONTRADO => return Ok(()),
                Err(e) => return Err(e.message()),
            };
            let destino = CURRENT_USER.create(para).map_err(|e| e.message())?;
            destino.set_value(id, &valor).map_err(|e| e.message())?;
            origem.remove_value(id).map_err(|e| e.message())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_interpreta_valores_e_chave_ausente() {
        assert_eq!(interpretar_defaults(true, "1\n", ""), Ok(Some(Valor::Booleano(true))));
        assert_eq!(interpretar_defaults(true, "0\n", ""), Ok(Some(Valor::Booleano(false))));
        assert_eq!(interpretar_defaults(true, "YES", ""), Ok(Some(Valor::Booleano(true))));
        assert_eq!(interpretar_defaults(false, "", "The domain/default pair of (x, y) does not exist\n"), Ok(None));
        assert!(interpretar_defaults(false, "", "permission denied").is_err());
        assert!(interpretar_defaults(true, "0.5", "").is_err());
        assert!(interpretar_defaults(true, "", "").is_err());
    }

    #[test]
    fn plist_extrai_o_comando() {
        let a = "<dict><key>Label</key><string>x</string><key>ProgramArguments</key><array><string>/Applications/Foo.app/foo</string><string>--bg</string></array></dict>";
        assert_eq!(comando_do_plist(a).as_deref(), Some("/Applications/Foo.app/foo"));
        let b = "<key>Program</key>\n<string> /usr/bin/bar </string><key>ProgramArguments</key><array><string>outro</string></array>";
        assert_eq!(comando_do_plist(b).as_deref(), Some("/usr/bin/bar"));
        assert_eq!(comando_do_plist("bplist00\u{1}\u{2}"), None);
        assert_eq!(comando_do_plist(""), None);
    }

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("otimizaai-launchagents-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn plist(pasta: &Path, nome: &str) {
        std::fs::write(
            pasta.join(nome),
            "<dict><key>ProgramArguments</key><array><string>/Applications/A.app/a</string></array></dict>",
        )
        .unwrap();
    }

    #[test]
    fn launchagents_lista_desliga_e_liga_sem_apagar() {
        let pasta = pasta_de_teste("fluxo");
        plist(&pasta, "com.a.app.plist");
        plist(&pasta, "com.b.app.plist");
        std::fs::write(pasta.join("leiame.txt"), "x").unwrap();
        let ini = InicializacaoLaunchAgents { pasta: pasta.clone() };
        let mut lista = ini.listar().unwrap();
        lista.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(lista.len(), 2);
        assert!(lista.iter().all(|a| a.ativo));
        assert_eq!(lista[0].comando, "/Applications/A.app/a");

        ini.definir("com.a.app", false).unwrap();
        assert!(!pasta.join("com.a.app.plist").exists());
        assert!(pasta.join(format!("com.a.app{SUFIXO_DESLIGADO}")).exists(), "o arquivo continua lá");
        let lista = ini.listar().unwrap();
        assert_eq!(lista.len(), 2);
        assert!(!lista.iter().find(|a| a.id == "com.a.app").unwrap().ativo);

        ini.definir("com.a.app", true).unwrap();
        assert!(pasta.join("com.a.app.plist").exists());
        assert!(ini.listar().unwrap().iter().all(|a| a.ativo));
        // Repetir é inofensivo
        ini.definir("com.a.app", true).unwrap();
        std::fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn launchagents_recusa_id_com_caminho_item_inexistente_e_colisao() {
        let pasta = pasta_de_teste("recusas");
        plist(&pasta, "com.a.app.plist");
        let ini = InicializacaoLaunchAgents { pasta: pasta.clone() };
        for ruim in ["", "../x", "a/b", "a\\b", ".."] {
            assert!(ini.definir(ruim, false).is_err(), "{ruim:?}");
        }
        assert!(ini.definir("nao.existe", false).is_err());
        plist(&pasta, &format!("com.a.app{SUFIXO_DESLIGADO}"));
        assert!(ini.definir("com.a.app", false).is_err(), "não sobrescreve");
        assert!(pasta.join("com.a.app.plist").exists());
        std::fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn launchagents_sem_a_pasta_e_lista_vazia() {
        let ini = InicializacaoLaunchAgents { pasta: std::env::temp_dir().join("otimizaai-sem-esta-pasta-xyz") };
        assert_eq!(ini.listar().unwrap(), vec![]);
    }

    #[cfg(unix)]
    #[test]
    fn launchagents_ignora_link_simbolico() {
        let pasta = pasta_de_teste("link");
        plist(&pasta, "real.plist");
        std::os::unix::fs::symlink(pasta.join("real.plist"), pasta.join("link.plist")).unwrap();
        let ids: Vec<String> = InicializacaoLaunchAgents { pasta: pasta.clone() }.listar().unwrap().into_iter().map(|a| a.id).collect();
        assert_eq!(ids, vec!["real".to_string()]);
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
