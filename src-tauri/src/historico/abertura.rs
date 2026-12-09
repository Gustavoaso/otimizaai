use super::db::Db;
use std::path::{Path, PathBuf};

const NOME_ARQUIVO: &str = "otimizaai_historico.db";

/// Onde fica o banco. Sem a pasta de dados do app, usa a pasta temporária do sistema:
/// um caminho relativo dependeria de onde o app foi aberto (pode ser uma pasta sem escrita).
// PREMISSA: o histórico guarda só 24 h (RN02), então perdê-lo ao limpar a pasta temporária é aceitável
pub fn resolver_caminho(pasta_dados: Option<PathBuf>) -> PathBuf {
    pasta_dados
        .unwrap_or_else(|| std::env::temp_dir().join("OtimizaAi"))
        .join(NOME_ARQUIVO)
}

/// Abre o banco do histórico; a falha volta como mensagem pronta para a tela (RN14)
pub fn abrir_banco(caminho: &Path) -> Result<Db, String> {
    Db::abrir(caminho).map_err(|e| {
        format!(
            "Não foi possível abrir o histórico em {} ({e}). Verifique a permissão da pasta e o espaço em disco; \
             se o arquivo estiver corrompido, apague-o e abra o OtimizaAí de novo.",
            caminho.display()
        )
    })
}

/// Banco do disco; se falhar, segue com um banco só em memória e devolve o aviso.
/// Erro só se nem o banco em memória abrir.
// PREMISSA: seguir sem histórico gravado é melhor que fechar o app; o aviso fica visível na tela
pub fn abrir_ou_memoria(caminho: &Path) -> Result<(Db, Option<String>), String> {
    match abrir_banco(caminho) {
        Ok(db) => Ok((db, None)),
        Err(aviso) => {
            let db = abrir_banco(Path::new(":memory:"))?;
            Ok((db, Some(format!("{aviso} Até lá, o histórico vale só enquanto o app estiver aberto."))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pasta_teste(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("otimizaai-abertura-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        pasta
    }

    #[test]
    fn arquivo_corrompido_devolve_erro_amigavel_sem_panic() {
        let pasta = pasta_teste("corrompido");
        let caminho = pasta.join(NOME_ARQUIVO);
        std::fs::write(&caminho, "isto não é um banco SQLite, é lixo ".repeat(50)).unwrap();

        let erro = abrir_banco(&caminho).err().expect("deveria falhar");
        let _ = std::fs::remove_dir_all(&pasta);

        assert!(erro.starts_with("Não foi possível abrir o histórico"));
        assert!(erro.contains("corrompido"));
    }

    #[test]
    fn pasta_impossivel_de_criar_devolve_erro_amigavel() {
        let pasta = pasta_teste("invalido");
        let arquivo = pasta.join("arquivo-comum");
        std::fs::write(&arquivo, "x").unwrap();

        // A "pasta" do banco é um arquivo: não dá para criar nem abrir
        let erro = abrir_banco(&arquivo.join(NOME_ARQUIVO)).err().expect("deveria falhar");
        let _ = std::fs::remove_dir_all(&pasta);

        assert!(erro.starts_with("Não foi possível abrir o histórico"));
    }

    #[test]
    fn falha_no_disco_segue_em_memoria_com_aviso() {
        let pasta = pasta_teste("memoria");
        let arquivo = pasta.join("arquivo-comum");
        std::fs::write(&arquivo, "x").unwrap();

        let (db, aviso) = abrir_ou_memoria(&arquivo.join(NOME_ARQUIVO)).unwrap();
        let _ = std::fs::remove_dir_all(&pasta);

        assert!(aviso.unwrap().contains("só enquanto o app estiver aberto"));
        assert!(db.consultar("cpu_uso", 60).unwrap().is_empty());
    }

    #[test]
    fn banco_saudavel_abre_sem_aviso() {
        let pasta = pasta_teste("saudavel");
        let (_, aviso) = abrir_ou_memoria(&pasta.join(NOME_ARQUIVO)).unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(aviso.is_none());
    }

    #[test]
    fn caminho_e_sempre_absoluto() {
        let sem_pasta = resolver_caminho(None);
        assert!(sem_pasta.is_absolute());
        assert!(sem_pasta.ends_with(NOME_ARQUIVO));
        assert_eq!(
            resolver_caminho(Some(PathBuf::from("/dados/app"))),
            PathBuf::from("/dados/app").join(NOME_ARQUIVO)
        );
    }
}
