//! Arquivo de log do app (`otimizaai.log`, na pasta de dados do app, junto do histórico).
//! Só erros técnicos das leituras, sem dado pessoal. Cada erro entra uma vez por mudança
//! (não a cada 2,5 s): repetir o mesmo texto não grava de novo, e uma leitura boa zera o aviso.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const NOME_ARQUIVO: &str = "otimizaai.log";
const NOME_ANTIGO: &str = "otimizaai.log.antigo";
/// PREMISSA: 256 KB por arquivo (mais o `.antigo`) bastam para um log de erros raros
const LIMITE_BYTES: u64 = 256 * 1024;

pub struct Registro {
    pasta: PathBuf,
    ultimos: HashMap<String, String>,
}

impl Registro {
    pub fn novo(pasta: PathBuf) -> Self {
        Registro { pasta, ultimos: HashMap::new() }
    }

    /// Grava uma linha se o texto mudou desde o último desta `chave`; devolve se gravou
    pub fn registrar(&mut self, chave: &str, texto: &str) -> bool {
        let texto = texto.replace(['\r', '\n'], " ");
        if self.ultimos.get(chave).is_some_and(|ultimo| *ultimo == texto) {
            return false;
        }
        self.ultimos.insert(chave.to_string(), texto.clone());
        let segundos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.gravar(&format!("{segundos} {chave}: {texto}\n"));
        true
    }

    /// A leitura voltou a funcionar: o mesmo erro, se voltar, é uma ocorrência nova
    pub fn limpar(&mut self, chave: &str) {
        self.ultimos.remove(chave);
    }

    fn gravar(&self, linha: &str) {
        // Falha ao gravar o log nunca atrapalha a coleta
        let arquivo = self.pasta.join(NOME_ARQUIVO);
        if fs::metadata(&arquivo).is_ok_and(|m| m.len() > LIMITE_BYTES) {
            let _ = fs::rename(&arquivo, self.pasta.join(NOME_ANTIGO));
        }
        let _ = fs::create_dir_all(&self.pasta);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&arquivo) {
            let _ = f.write_all(linha.as_bytes());
        }
    }
}

static GLOBAL: Mutex<Option<Registro>> = Mutex::new(None);

/// Liga o log do app na pasta indicada; antes disso (e nos testes) nada é gravado
pub fn iniciar(pasta: PathBuf) {
    *GLOBAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Registro::novo(pasta));
}

pub fn registrar(chave: &str, texto: &str) {
    if let Some(r) = GLOBAL.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        r.registrar(chave, texto);
    }
}

pub fn limpar(chave: &str) {
    if let Some(r) = GLOBAL.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        r.limpar(chave);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("otimizaai-registro-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&pasta);
        pasta
    }

    fn linhas(pasta: &PathBuf) -> Vec<String> {
        fs::read_to_string(pasta.join(NOME_ARQUIVO)).unwrap_or_default().lines().map(String::from).collect()
    }

    #[test]
    fn grava_uma_vez_por_mudanca_de_erro() {
        let pasta = pasta_de_teste("mudanca");
        let mut r = Registro::novo(pasta.clone());

        assert!(r.registrar("wmi_gpu", "erro A"));
        assert!(!r.registrar("wmi_gpu", "erro A"));
        assert!(!r.registrar("wmi_gpu", "erro A"));
        assert!(r.registrar("wmi_gpu", "erro B"));
        // outra chave tem o próprio último erro
        assert!(r.registrar("wmi_cpu", "erro B"));

        let l = linhas(&pasta);
        assert_eq!(l.len(), 3);
        assert!(l[0].ends_with("wmi_gpu: erro A"));
        assert!(l[1].ends_with("wmi_gpu: erro B"));
        let _ = fs::remove_dir_all(&pasta);
    }

    #[test]
    fn leitura_boa_zera_e_o_mesmo_erro_volta_a_ser_gravado() {
        let pasta = pasta_de_teste("limpar");
        let mut r = Registro::novo(pasta.clone());

        assert!(r.registrar("wmi_gpu", "erro A"));
        r.limpar("wmi_gpu");
        assert!(r.registrar("wmi_gpu", "erro A"));
        assert_eq!(linhas(&pasta).len(), 2);
        let _ = fs::remove_dir_all(&pasta);
    }

    #[test]
    fn quebra_de_linha_no_texto_nao_vira_linha_nova() {
        let pasta = pasta_de_teste("quebra");
        let mut r = Registro::novo(pasta.clone());

        r.registrar("x", "primeira\nsegunda\r\nterceira");

        assert_eq!(linhas(&pasta).len(), 1);
        assert!(linhas(&pasta)[0].ends_with("x: primeira segunda  terceira"));
        let _ = fs::remove_dir_all(&pasta);
    }

    #[test]
    fn arquivo_grande_vai_para_o_antigo() {
        let pasta = pasta_de_teste("rotacao");
        fs::create_dir_all(&pasta).unwrap();
        fs::write(pasta.join(NOME_ARQUIVO), vec![b'x'; LIMITE_BYTES as usize + 1]).unwrap();
        let mut r = Registro::novo(pasta.clone());

        r.registrar("x", "novo");

        assert_eq!(linhas(&pasta).len(), 1);
        assert!(pasta.join(NOME_ANTIGO).exists());
        let _ = fs::remove_dir_all(&pasta);
    }
}
