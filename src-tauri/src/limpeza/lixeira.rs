//! Lixeira atrás de uma interface (RN23b.10, D-041): Windows pela crate `trash`, macOS por
//! `NSFileManager` (guarda o caminho devolvido), versão falsa nos testes. Em outros sistemas
//! (como o Linux de desenvolvimento) só existe um stub que recusa mover.

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaLixeira {
    /// Referência opaca que a lixeira devolve ao mover; é o que o Desfazer usa
    pub referencia: String,
    /// Texto para a tela (caminho original ou nome)
    pub exibicao: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErroRestaurar {
    /// Já existe algo no caminho original: nunca sobrescreve (RN23b.7)
    Colisao,
    /// O item já não está na lixeira
    Indisponivel,
    Outro(String),
}

pub trait Lixeira: Send + Sync {
    /// Move para a lixeira e devolve a referência. `Err` traz o motivo para o usuário
    fn mover(&self, caminho: &Path) -> Result<String, String>;
    fn restaurar(&self, referencia: &str, original: &Path) -> Result<(), ErroRestaurar>;
    fn existe(&self, referencia: &str) -> bool;
    fn listar(&self) -> Result<Vec<EntradaLixeira>, String>;
    /// Apaga de vez um item que já está na lixeira
    fn apagar_de_vez(&self, referencia: &str) -> Result<(), String>;
    /// Referências de itens já movidos (uma por caminho, na mesma ordem; vazia se não achou).
    /// Para lixeiras cujo `mover` não devolve a referência: acha todas numa só consulta.
    fn referencias(&self, caminhos: &[&Path]) -> Vec<String> {
        vec![String::new(); caminhos.len()]
    }
}

pub fn do_sistema() -> Box<dyn Lixeira> {
    #[cfg(windows)]
    return Box::new(LixeiraWindows);
    #[cfg(target_os = "macos")]
    return Box::new(LixeiraMacos);
    #[cfg(not(any(windows, target_os = "macos")))]
    return Box::new(LixeiraIndisponivel);
}

/// Mensagem para o motivo de um item pulado, a partir do erro do sistema
#[cfg(any(test, target_os = "macos", windows))]
fn motivo_do_erro(erro: &std::io::Error) -> String {
    match erro.kind() {
        std::io::ErrorKind::PermissionDenied => "Sem permissão para mover (ou o item está em uso)".into(),
        std::io::ErrorKind::NotFound => "O item já não existe".into(),
        _ => format!("Não foi possível mover: {erro}"),
    }
}

// ---- Lixeira que é uma pasta comum (macOS: ~/.Trash; testes: pasta temporária) ----

#[cfg(any(test, target_os = "macos"))]
mod em_pasta {
    use super::*;
    use std::path::Path;

    pub fn restaurar(referencia: &str, original: &Path) -> Result<(), ErroRestaurar> {
        if referencia.is_empty() {
            return Err(ErroRestaurar::Indisponivel);
        }
        let guardado = Path::new(referencia);
        if std::fs::symlink_metadata(guardado).is_err() {
            return Err(ErroRestaurar::Indisponivel);
        }
        // Checa de novo na hora de mover: rename sobrescreveria um arquivo no lugar
        if std::fs::symlink_metadata(original).is_ok() {
            return Err(ErroRestaurar::Colisao);
        }
        std::fs::rename(guardado, original).map_err(|e| ErroRestaurar::Outro(e.to_string()))
    }

    pub fn existe(referencia: &str) -> bool {
        !referencia.is_empty() && std::fs::symlink_metadata(referencia).is_ok()
    }

    pub fn listar(pasta: &Path) -> Result<Vec<EntradaLixeira>, String> {
        let entradas = match std::fs::read_dir(pasta) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(format!("Não foi possível ler a lixeira: {e}")),
        };
        let mut itens = vec![];
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            // Medida sem as regras de nunca-entra: o item já está na lixeira; link conta como o arquivo do link
            let bytes = tamanho(&caminho);
            itens.push(EntradaLixeira {
                referencia: caminho.to_string_lossy().into_owned(),
                exibicao: entrada.file_name().to_string_lossy().into_owned(),
                bytes,
            });
        }
        Ok(itens)
    }

    fn tamanho(caminho: &Path) -> u64 {
        let Ok(m) = std::fs::symlink_metadata(caminho) else { return 0 };
        if !m.is_dir() {
            return m.len();
        }
        std::fs::read_dir(caminho)
            .map(|es| es.flatten().map(|e| tamanho(&e.path())).sum())
            .unwrap_or(0)
    }

    pub fn apagar_de_vez(referencia: &str) -> Result<(), String> {
        let caminho = Path::new(referencia);
        let m = std::fs::symlink_metadata(caminho).map_err(|e| motivo_do_erro(&e))?;
        let r = if m.is_dir() { std::fs::remove_dir_all(caminho) } else { std::fs::remove_file(caminho) };
        r.map_err(|e| format!("Não foi possível apagar: {e}"))
    }
}

// ---- Versão falsa (testes) ----

#[cfg(test)]
pub struct LixeiraFalsa {
    pub pasta: std::path::PathBuf,
    /// Caminhos que a lixeira recusa mover, com o motivo (arquivo em uso, sem permissão)
    pub recusa: std::sync::Mutex<Vec<(std::path::PathBuf, String)>>,
    contador: std::sync::atomic::AtomicU32,
}

#[cfg(test)]
impl LixeiraFalsa {
    pub fn nova(pasta: std::path::PathBuf) -> Self {
        std::fs::create_dir_all(&pasta).unwrap();
        LixeiraFalsa { pasta, recusa: Default::default(), contador: Default::default() }
    }
}

#[cfg(test)]
impl Lixeira for LixeiraFalsa {
    fn mover(&self, caminho: &Path) -> Result<String, String> {
        if let Some((_, motivo)) = self.recusa.lock().unwrap().iter().find(|(c, _)| c == caminho) {
            return Err(motivo.clone());
        }
        let n = self.contador.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let nome = caminho.file_name().unwrap().to_string_lossy().into_owned();
        let destino = self.pasta.join(format!("{n}-{nome}"));
        std::fs::rename(caminho, &destino).map_err(|e| motivo_do_erro(&e))?;
        Ok(destino.to_string_lossy().into_owned())
    }

    fn restaurar(&self, referencia: &str, original: &Path) -> Result<(), ErroRestaurar> {
        em_pasta::restaurar(referencia, original)
    }

    fn existe(&self, referencia: &str) -> bool {
        em_pasta::existe(referencia)
    }

    fn listar(&self) -> Result<Vec<EntradaLixeira>, String> {
        em_pasta::listar(&self.pasta)
    }

    fn apagar_de_vez(&self, referencia: &str) -> Result<(), String> {
        em_pasta::apagar_de_vez(referencia)
    }
}

// ---- Sem lixeira (sistemas sem suporte) ----

#[cfg(not(any(windows, target_os = "macos")))]
pub struct LixeiraIndisponivel;

#[cfg(not(any(windows, target_os = "macos")))]
impl Lixeira for LixeiraIndisponivel {
    fn mover(&self, _: &Path) -> Result<String, String> {
        Err("A lixeira não está disponível neste sistema.".into())
    }
    fn restaurar(&self, _: &str, _: &Path) -> Result<(), ErroRestaurar> {
        Err(ErroRestaurar::Indisponivel)
    }
    fn existe(&self, _: &str) -> bool {
        false
    }
    fn listar(&self) -> Result<Vec<EntradaLixeira>, String> {
        Ok(vec![])
    }
    fn apagar_de_vez(&self, _: &str) -> Result<(), String> {
        Err("A lixeira não está disponível neste sistema.".into())
    }
}

// ---- macOS: NSFileManager ----

#[cfg(target_os = "macos")]
pub struct LixeiraMacos;

#[cfg(target_os = "macos")]
impl LixeiraMacos {
    fn pasta() -> std::path::PathBuf {
        // ~/.Trash: onde o sistema coloca os itens do volume do usuário
        std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".Trash")).unwrap_or_default()
    }
}

#[cfg(target_os = "macos")]
impl Lixeira for LixeiraMacos {
    fn mover(&self, caminho: &Path) -> Result<String, String> {
        use objc2_foundation::{NSFileManager, NSString, NSURL};
        let texto = caminho.to_str().ok_or("O nome do item não é texto válido")?;
        let url = NSURL::fileURLWithPath(&NSString::from_str(texto));
        let mut devolvido = None;
        NSFileManager::defaultManager()
            .trashItemAtURL_resultingItemURL_error(&url, Some(&mut devolvido))
            .map_err(|e| format!("Não foi possível mover: {}", e.localizedDescription()))?;
        // Se o sistema não devolver o caminho, o item foi movido mas o Desfazer não o acha (fica indisponível)
        Ok(devolvido.and_then(|u| u.path()).map(|p| p.to_string()).unwrap_or_default())
    }

    fn restaurar(&self, referencia: &str, original: &Path) -> Result<(), ErroRestaurar> {
        em_pasta::restaurar(referencia, original)
    }

    fn existe(&self, referencia: &str) -> bool {
        em_pasta::existe(referencia)
    }

    fn listar(&self) -> Result<Vec<EntradaLixeira>, String> {
        em_pasta::listar(&Self::pasta())
    }

    fn apagar_de_vez(&self, referencia: &str) -> Result<(), String> {
        // Só o que está dentro de ~/.Trash: a referência vem do plano, mas o limite é conferido aqui também
        if !Path::new(referencia).starts_with(Self::pasta()) {
            return Err("O item não está na lixeira do usuário".into());
        }
        em_pasta::apagar_de_vez(referencia)
    }
}

// ---- Windows: crate `trash` ----

#[cfg(windows)]
pub struct LixeiraWindows;

#[cfg(windows)]
impl LixeiraWindows {
    fn achar(referencia: &str, original: &Path) -> Result<Option<trash::TrashItem>, String> {
        let itens = trash::os_limited::list().map_err(|e| e.to_string())?;
        let igual = |a: &Path, b: &Path| a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase();
        Ok(itens.into_iter().filter(|i| if referencia.is_empty() { igual(&i.original_path(), original) } else { i.id.to_string_lossy() == referencia })
            .max_by_key(|i| i.time_deleted))
    }
}

#[cfg(windows)]
impl Lixeira for LixeiraWindows {
    fn mover(&self, caminho: &Path) -> Result<String, String> {
        trash::delete(caminho).map_err(|e| format!("Não foi possível mover (o item pode estar em uso): {e}"))?;
        // A crate não devolve o identificador e listar a lixeira inteira a cada item era O(n²) (causa da
        // lentidão da limpeza). Fica vazio aqui e `referencias` resolve tudo de uma vez no fim; se não
        // achar, o Desfazer procura o item pelo caminho original.
        Ok(String::new())
    }

    fn referencias(&self, caminhos: &[&Path]) -> Vec<String> {
        let vazio = || vec![String::new(); caminhos.len()];
        let Ok(itens) = trash::os_limited::list() else { return vazio() };
        let chave = |p: &Path| p.to_string_lossy().to_lowercase();
        // Para cada caminho original, o item mais recente (o que acabou de entrar)
        let mut recentes: std::collections::HashMap<String, &trash::TrashItem> = std::collections::HashMap::new();
        for item in &itens {
            let k = chave(&item.original_path());
            match recentes.get(&k) {
                Some(atual) if atual.time_deleted >= item.time_deleted => {}
                _ => {
                    recentes.insert(k, item);
                }
            }
        }
        caminhos.iter().map(|c| recentes.get(&chave(c)).map(|i| i.id.to_string_lossy().into_owned()).unwrap_or_default()).collect()
    }

    fn restaurar(&self, referencia: &str, original: &Path) -> Result<(), ErroRestaurar> {
        let item = Self::achar(referencia, original).map_err(ErroRestaurar::Outro)?.ok_or(ErroRestaurar::Indisponivel)?;
        match trash::os_limited::restore_all([item]) {
            Ok(()) => Ok(()),
            Err(trash::Error::RestoreCollision { .. }) => Err(ErroRestaurar::Colisao),
            Err(e) => Err(ErroRestaurar::Outro(e.to_string())),
        }
    }

    fn existe(&self, referencia: &str) -> bool {
        !referencia.is_empty() && Self::achar(referencia, Path::new("")).ok().flatten().is_some()
    }

    fn listar(&self) -> Result<Vec<EntradaLixeira>, String> {
        let itens = trash::os_limited::list().map_err(|e| e.to_string())?;
        Ok(itens
            .into_iter()
            .map(|i| {
                let bytes = trash::os_limited::metadata(&i).ok().and_then(|m| m.size.size()).unwrap_or(0);
                EntradaLixeira {
                    referencia: i.id.to_string_lossy().into_owned(),
                    exibicao: i.original_path().to_string_lossy().into_owned(),
                    bytes,
                }
            })
            .collect())
    }

    fn apagar_de_vez(&self, referencia: &str) -> Result<(), String> {
        let item = Self::achar(referencia, Path::new(""))?.ok_or("O item já não está na lixeira")?;
        trash::os_limited::purge_all([item]).map_err(|e| format!("Não foi possível apagar: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpeza::regras::teste::Pasta;

    fn lixeira(p: &Pasta) -> LixeiraFalsa {
        LixeiraFalsa::nova(p.0.join("lixeira"))
    }

    #[test]
    fn mover_e_restaurar_devolvem_o_arquivo_ao_lugar() {
        let p = Pasta::nova("lixeira-ida-volta");
        let l = lixeira(&p);
        let arq = p.arquivo("a/doc.txt", 10);
        let referencia = l.mover(&arq).unwrap();
        assert!(!arq.exists());
        assert!(l.existe(&referencia));
        l.restaurar(&referencia, &arq).unwrap();
        assert!(arq.exists());
        assert!(!l.existe(&referencia));
    }

    #[test]
    fn restaurar_nao_sobrescreve_colisao() {
        let p = Pasta::nova("lixeira-colisao");
        let l = lixeira(&p);
        let arq = p.arquivo("a/doc.txt", 10);
        let referencia = l.mover(&arq).unwrap();
        std::fs::write(&arq, b"novo").unwrap();
        assert_eq!(l.restaurar(&referencia, &arq), Err(ErroRestaurar::Colisao));
        assert_eq!(std::fs::read(&arq).unwrap(), b"novo");
        assert!(l.existe(&referencia), "continua na lixeira");
    }

    #[test]
    fn restaurar_item_que_saiu_da_lixeira_e_indisponivel() {
        let p = Pasta::nova("lixeira-sumiu");
        let l = lixeira(&p);
        let arq = p.arquivo("doc.txt", 1);
        let referencia = l.mover(&arq).unwrap();
        std::fs::remove_file(&referencia).unwrap();
        assert_eq!(l.restaurar(&referencia, &arq), Err(ErroRestaurar::Indisponivel));
        assert_eq!(l.restaurar("", &arq), Err(ErroRestaurar::Indisponivel));
    }

    #[test]
    fn listar_e_apagar_de_vez() {
        let p = Pasta::nova("lixeira-listar");
        let l = lixeira(&p);
        let referencia = l.mover(&p.arquivo("a.txt", 30)).unwrap();
        l.mover(&p.arquivo("pasta/b.txt", 20)).unwrap();
        let lista = l.listar().unwrap();
        assert_eq!(lista.len(), 2);
        assert_eq!(lista.iter().map(|e| e.bytes).sum::<u64>(), 50);
        l.apagar_de_vez(&referencia).unwrap();
        assert_eq!(l.listar().unwrap().len(), 1);
        assert!(!l.existe(&referencia));
    }

    #[test]
    fn motivo_diferencia_permissao_de_ausencia() {
        use std::io::{Error, ErrorKind};
        assert!(motivo_do_erro(&Error::from(ErrorKind::PermissionDenied)).contains("permissão"));
        assert!(motivo_do_erro(&Error::from(ErrorKind::NotFound)).contains("não existe"));
    }
}
