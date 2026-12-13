//! Pastas de nuvem (RN23a): a varredura não entra nelas, para não forçar o download de arquivos.

// PREMISSA: o reconhecimento é pelo nome da pasta (OneDrive, iCloud Drive, Dropbox, Google Drive e
// as pastas do macOS que os contêm). Pasta de usuário com nome parecido também fica de fora: o erro
// é para o lado seguro (não ler). Confirmar com: dono
pub fn eh_pasta_de_nuvem(nome: &str) -> bool {
    let nome = nome.to_lowercase();
    nome.starts_with("onedrive")
        || nome.starts_with("dropbox")
        || nome.starts_with("google drive")
        || nome.starts_with("googledrive")
        || nome == "icloud drive"
        || nome == "iclouddrive"
        // macOS: ~/Library/CloudStorage e ~/Library/Mobile Documents guardam as nuvens
        || nome == "cloudstorage"
        || nome == "mobile documents"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconhece_as_nuvens_comuns_sem_diferenciar_caixa() {
        for nome in [
            "OneDrive",
            "OneDrive - Empresa Fictícia",
            "onedrive-pessoal",
            "Dropbox",
            "Dropbox (Pessoal)",
            "Google Drive",
            "GoogleDrive-conta@exemplo.com",
            "iCloud Drive",
            "CloudStorage",
            "Mobile Documents",
        ] {
            assert!(eh_pasta_de_nuvem(nome), "{nome}");
        }
    }

    #[test]
    fn pasta_comum_nao_e_nuvem() {
        for nome in ["Documentos", "Jogos", "Downloads", "", "drive", "Meu OneDrive antigo"] {
            assert!(!eh_pasta_de_nuvem(nome), "{nome}");
        }
    }
}
