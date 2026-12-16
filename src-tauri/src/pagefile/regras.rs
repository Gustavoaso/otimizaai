//! Regra pura do pagefile: soma os arquivos lidos e calcula o quanto do tamanho foi usado no pico.

use serde::Serialize;

/// Um arquivo de paginação como o Windows informa (MB)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoBruto {
    pub tamanho_mb: u64,
    pub pico_mb: u64,
}

/// O que a leitura devolve. `gerenciado` é `None` quando o Windows não informou
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagefileBruto {
    pub arquivos: Vec<ArquivoBruto>,
    pub gerenciado: Option<bool>,
}

/// Leitura atrás de interface: nos testes entra uma versão falsa
pub trait LeitorPagefile: Send + Sync {
    fn ler(&self) -> Result<PagefileBruto, String>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PagefileVisivel {
    pub tamanho_mb: u64,
    pub pico_mb: u64,
    /// `None`: o Windows não disse se o tamanho é gerenciado pelo sistema
    pub gerenciado: Option<bool>,
    /// Pico sobre o tamanho, de 0 a 100; `None` quando não há arquivo de paginação (divisão por zero)
    pub percentual_pico: Option<u8>,
}

pub fn visivel(bruto: PagefileBruto) -> PagefileVisivel {
    let tamanho_mb: u64 = bruto.arquivos.iter().map(|a| a.tamanho_mb).sum();
    let pico_mb: u64 = bruto.arquivos.iter().map(|a| a.pico_mb).sum();
    let percentual_pico = (tamanho_mb > 0).then(|| (pico_mb.saturating_mul(100) / tamanho_mb).min(100) as u8);
    PagefileVisivel { tamanho_mb, pico_mb, gerenciado: bruto.gerenciado, percentual_pico }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arq(tamanho_mb: u64, pico_mb: u64) -> ArquivoBruto {
        ArquivoBruto { tamanho_mb, pico_mb }
    }

    #[test]
    fn um_arquivo_gerenciado() {
        let v = visivel(PagefileBruto { arquivos: vec![arq(8192, 3482)], gerenciado: Some(true) });
        assert_eq!(v, PagefileVisivel { tamanho_mb: 8192, pico_mb: 3482, gerenciado: Some(true), percentual_pico: Some(42) });
    }

    #[test]
    fn tamanho_fixo_com_pico_perto_do_limite() {
        let v = visivel(PagefileBruto { arquivos: vec![arq(4096, 4000)], gerenciado: Some(false) });
        assert_eq!(v.gerenciado, Some(false));
        assert_eq!(v.percentual_pico, Some(97));
    }

    #[test]
    fn varios_arquivos_somam() {
        let v = visivel(PagefileBruto { arquivos: vec![arq(2048, 1024), arq(2048, 3072)], gerenciado: None });
        assert_eq!((v.tamanho_mb, v.pico_mb, v.gerenciado), (4096, 4096, None));
        assert_eq!(v.percentual_pico, Some(100));
    }

    #[test]
    fn pico_acima_do_tamanho_nao_passa_de_100() {
        let v = visivel(PagefileBruto { arquivos: vec![arq(1000, 1500)], gerenciado: Some(false) });
        assert_eq!(v.percentual_pico, Some(100));
    }

    #[test]
    fn sem_arquivo_nao_divide_por_zero() {
        let v = visivel(PagefileBruto { arquivos: vec![], gerenciado: Some(true) });
        assert_eq!((v.tamanho_mb, v.pico_mb, v.percentual_pico), (0, 0, None));
        // Arquivo de tamanho zero também não tem percentual
        assert_eq!(visivel(PagefileBruto { arquivos: vec![arq(0, 0)], gerenciado: None }).percentual_pico, None);
    }
}
