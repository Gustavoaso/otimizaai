//! Gera o plano de limpeza (RN23b.1 e RN23b.2): só lê, nunca apaga nem segue link.

use super::alvos::{Alvo, Modo};
use super::lixeira::Lixeira;
use super::regras::{SEGUNDOS_POR_DIA, eh_link, medir, nunca_entra};
use super::tipos::{Categoria, Confianca, ItemPlano, Origem, Plano, TipoItem};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn candidatos(alvo: &Alvo) -> Vec<PathBuf> {
    match alvo.modo {
        Modo::PastaInteira => vec![alvo.raiz.clone()],
        Modo::Entradas => {
            let Ok(entradas) = std::fs::read_dir(&alvo.raiz) else { return vec![] };
            let mut c: Vec<PathBuf> = entradas
                .flatten()
                .filter(|e| (alvo.filtro)(&e.file_name().to_string_lossy().to_lowercase()))
                .map(|e| e.path())
                .collect();
            c.sort();
            c
        }
    }
}

/// Idade pela data mais recente do item: "com mais de N dias" é estritamente maior que N dias
pub fn velho_o_bastante(modificado_em: i64, agora: i64, dias: u64) -> bool {
    agora - modificado_em > dias as i64 * SEGUNDOS_POR_DIA
}

fn item_do_alvo(alvo: &Alvo, caminho: &Path, agora: i64, raizes_sistema: &[&str]) -> Option<(Origem, u64, TipoItem)> {
    if nunca_entra(caminho, raizes_sistema).is_some() {
        return None;
    }
    let metadados = std::fs::symlink_metadata(caminho).ok()?;
    if eh_link(&metadados) {
        return None;
    }
    let medida = medir(caminho).ok()?;
    if medida.bytes == 0 {
        return None;
    }
    if alvo.dias.is_some_and(|d| !velho_o_bastante(medida.modificado_em, agora, d)) {
        return None;
    }
    let tipo = if metadados.is_dir() { TipoItem::Pasta } else { TipoItem::Arquivo };
    let origem = Origem { raiz: alvo.raiz.clone(), modificado_em: medida.modificado_em, referencia_lixeira: None };
    Some((origem, medida.bytes, tipo))
}

/// `lixeira`: com ela, o plano inclui o conteúdo da lixeira do sistema (só "apagar de vez")
pub fn gerar(alvos: &[Alvo], raizes_sistema: &[&str], agora: i64, lixeira: Option<&dyn Lixeira>) -> Plano {
    let mut vistos = HashSet::new();
    let mut itens: Vec<ItemPlano> = vec![];
    for alvo in alvos {
        for caminho in candidatos(alvo) {
            if !vistos.insert(caminho.clone()) {
                continue;
            }
            let Some((origem, bytes, tipo)) = item_do_alvo(alvo, &caminho, agora, raizes_sistema) else { continue };
            itens.push(novo_item(alvo.categoria, &caminho, bytes, tipo, origem, alvo.dias));
        }
    }
    if let Some(lixeira) = lixeira {
        for entrada in lixeira.listar().unwrap_or_default() {
            let origem = Origem { referencia_lixeira: Some(entrada.referencia), ..Origem::default() };
            let caminho = PathBuf::from(&entrada.exibicao);
            itens.push(novo_item(Categoria::LixeiraSistema, &caminho, entrada.bytes, TipoItem::Arquivo, origem, None));
        }
    }
    // Por categoria (Alta antes) e, dentro dela, o maior primeiro
    itens.sort_by(|a, b| {
        (a.confianca == Confianca::Media, a.categoria.texto(), std::cmp::Reverse(a.bytes))
            .cmp(&(b.confianca == Confianca::Media, b.categoria.texto(), std::cmp::Reverse(b.bytes)))
    });
    for (i, item) in itens.iter_mut().enumerate() {
        item.id = i as u32;
    }
    let bytes_alta = itens.iter().filter(|i| i.pre_marcado).map(|i| i.bytes).sum();
    let bytes_total = itens.iter().map(|i| i.bytes).sum();
    Plano { gerado_em: agora, itens, bytes_alta, bytes_total }
}

fn novo_item(
    categoria: Categoria,
    caminho: &Path,
    bytes: u64,
    tipo: TipoItem,
    origem: Origem,
    dias: Option<u64>,
) -> ItemPlano {
    let confianca = categoria.confianca();
    ItemPlano {
        id: 0,
        caminho: caminho.to_string_lossy().into_owned(),
        nome: caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        tipo,
        bytes,
        categoria,
        motivo: categoria.motivo(dias),
        confianca,
        // Só Alta vem marcada; Média e a lixeira dependem do usuário marcar em "revisar"
        pre_marcado: confianca == Confianca::Alta,
        origem,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limpeza::alvos::{Alvo, Modo};
    use crate::limpeza::lixeira::LixeiraFalsa;
    use crate::limpeza::regras::teste::{Pasta, envelhecer};

    const AGORA: i64 = 2_000_000_000;

    fn alvo(c: Categoria, raiz: PathBuf, modo: Modo, dias: Option<u64>) -> Alvo {
        Alvo { categoria: c, raiz, modo, dias, filtro: |_| true }
    }

    fn nomes(plano: &Plano) -> Vec<&str> {
        plano.itens.iter().map(|i| i.nome.as_str()).collect()
    }

    #[test]
    fn idade_limite_e_estritamente_maior_que_o_prazo() {
        for dias in [7u64, 30, 90] {
            let limite = AGORA - dias as i64 * SEGUNDOS_POR_DIA;
            assert!(!velho_o_bastante(limite, AGORA, dias), "exatamente {dias} dias não entra");
            assert!(!velho_o_bastante(limite + 1, AGORA, dias));
            assert!(velho_o_bastante(limite - 1, AGORA, dias), "{dias} dias e 1 s entra");
        }
    }

    #[test]
    fn temporarios_so_com_mais_de_7_dias() {
        let p = Pasta::nova("plano-idade");
        for (nome, dias, extra) in [("velho.tmp", 8, 0), ("limite.tmp", 7, 0), ("passou.tmp", 7, 1), ("novo.tmp", 1, 0)] {
            let f = p.arquivo(&format!("temp/{nome}"), 10);
            envelhecer(&f, AGORA, dias, extra);
        }
        let a = alvo(Categoria::TemporariosUsuario, p.0.join("temp"), Modo::Entradas, Some(7));
        let plano = gerar(&[a], &[], AGORA, None);
        let mut achados = nomes(&plano);
        achados.sort();
        assert_eq!(achados, ["passou.tmp", "velho.tmp"]);
    }

    #[test]
    fn pasta_e_velha_so_se_tudo_dentro_dela_e_velho() {
        let p = Pasta::nova("plano-pasta-idade");
        let velho = p.arquivo("temp/pasta/velho.bin", 10);
        let novo = p.arquivo("temp/pasta/novo.bin", 10);
        envelhecer(&velho, AGORA, 30, 0);
        envelhecer(&novo, AGORA, 1, 0);
        envelhecer(&p.0.join("temp/pasta"), AGORA, 30, 0);
        let a = alvo(Categoria::TemporariosUsuario, p.0.join("temp"), Modo::Entradas, Some(7));
        assert!(gerar(&[a], &[], AGORA, None).itens.is_empty());
    }

    #[test]
    fn alta_vem_marcada_e_media_nao_e_o_total_alta_soma_so_as_marcadas() {
        let p = Pasta::nova("plano-marcado");
        let t = p.arquivo("temp/a.tmp", 100);
        let l = p.arquivo("logs/b.log", 40);
        envelhecer(&t, AGORA, 8, 0);
        envelhecer(&l, AGORA, 31, 0);
        let alvos = [
            alvo(Categoria::Logs, p.0.join("logs"), Modo::Entradas, Some(30)),
            alvo(Categoria::TemporariosUsuario, p.0.join("temp"), Modo::Entradas, Some(7)),
        ];
        let plano = gerar(&alvos, &[], AGORA, None);
        assert_eq!(plano.itens.len(), 2);
        assert_eq!(plano.itens[0].categoria, Categoria::TemporariosUsuario, "Alta vem primeiro");
        assert!(plano.itens[0].pre_marcado);
        assert_eq!(plano.itens[1].confianca, Confianca::Media);
        assert!(!plano.itens[1].pre_marcado);
        assert_eq!((plano.bytes_alta, plano.bytes_total), (100, 140));
        assert_eq!(plano.itens.iter().map(|i| i.id).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn nunca_entra_pasta_com_git_chave_foto_ou_dentro_de_nuvem() {
        let p = Pasta::nova("plano-nunca");
        p.arquivo("d/repo/.git/HEAD", 1);
        p.arquivo("d/repo/a.txt", 5);
        p.arquivo("d/chave.pem", 5);
        p.arquivo("d/foto.JPG", 5);
        p.arquivo("d/ok.txt", 5);
        p.arquivo("OneDrive/Downloads/doc.txt", 5);
        let tudo = alvo(Categoria::Logs, p.0.join("d"), Modo::Entradas, None);
        let na_nuvem = alvo(Categoria::Logs, p.0.join("OneDrive/Downloads"), Modo::Entradas, None);
        let plano = gerar(&[tudo, na_nuvem], &[], AGORA, None);
        assert_eq!(nomes(&plano), ["ok.txt"]);
    }

    #[test]
    fn raiz_de_sistema_nunca_entra() {
        let p = Pasta::nova("plano-sistema");
        p.arquivo("windows/Temp/a.tmp", 5);
        let a = alvo(Categoria::Logs, p.0.join("windows/Temp"), Modo::Entradas, None);
        // O primeiro componente do caminho é a raiz de sistema: aqui, a pasta temporária inteira
        let sistema = [p.0.components().nth(1).unwrap().as_os_str().to_str().unwrap().to_lowercase()];
        let sistema_ref: Vec<&str> = sistema.iter().map(String::as_str).collect();
        assert!(gerar(std::slice::from_ref(&a), &sistema_ref, AGORA, None).itens.is_empty());
        assert_eq!(gerar(&[a], &[], AGORA, None).itens.len(), 1, "sem a regra o item entraria");
    }

    #[cfg(unix)]
    #[test]
    fn link_nao_e_seguido_nem_entra() {
        let p = Pasta::nova("plano-link");
        let fora = p.arquivo("fora/grande.bin", 1000);
        p.arquivo("d/ok.txt", 5);
        std::os::unix::fs::symlink(&fora, p.0.join("d/atalho.txt")).unwrap();
        std::os::unix::fs::symlink(p.0.join("fora"), p.0.join("d/atalho-pasta")).unwrap();
        let plano = gerar(&[alvo(Categoria::Logs, p.0.join("d"), Modo::Entradas, None)], &[], AGORA, None);
        assert_eq!(nomes(&plano), ["ok.txt"]);
    }

    #[test]
    fn pasta_inteira_vira_um_item_e_vazia_nao_entra() {
        let p = Pasta::nova("plano-inteira");
        p.arquivo("cache/a", 10);
        p.arquivo("cache/b/c", 20);
        std::fs::create_dir_all(p.0.join("vazia")).unwrap();
        let alvos = [
            alvo(Categoria::CacheNavegador, p.0.join("cache"), Modo::PastaInteira, None),
            alvo(Categoria::CacheNavegador, p.0.join("vazia"), Modo::PastaInteira, None),
            alvo(Categoria::CacheNavegador, p.0.join("nao-existe"), Modo::PastaInteira, None),
        ];
        let plano = gerar(&alvos, &[], AGORA, None);
        assert_eq!((plano.itens.len(), plano.itens[0].bytes), (1, 30));
        assert_eq!(plano.itens[0].tipo, TipoItem::Pasta);
    }

    #[test]
    fn lixeira_do_sistema_entra_sem_marca_e_com_referencia() {
        let p = Pasta::nova("plano-lixeira");
        let lixeira = LixeiraFalsa::nova(p.0.join("lixeira"));
        let f = p.arquivo("x/velho.txt", 70);
        lixeira.mover(&f).unwrap();
        let plano = gerar(&[], &[], AGORA, Some(&lixeira));
        assert_eq!(plano.itens.len(), 1);
        let item = &plano.itens[0];
        assert_eq!((item.categoria, item.pre_marcado, item.bytes), (Categoria::LixeiraSistema, false, 70));
        assert!(item.origem.referencia_lixeira.is_some());
        assert_eq!(plano.bytes_alta, 0);
    }

    #[test]
    fn mesmo_caminho_em_dois_alvos_entra_uma_vez() {
        let p = Pasta::nova("plano-dup");
        p.arquivo("d/a.txt", 5);
        let a = alvo(Categoria::Logs, p.0.join("d"), Modo::Entradas, None);
        assert_eq!(gerar(&[a.clone(), a], &[], AGORA, None).itens.len(), 1);
    }

    #[test]
    fn json_do_plano_nao_expoe_a_origem() {
        let p = Pasta::nova("plano-json");
        p.arquivo("d/a.txt", 5);
        let plano = gerar(&[alvo(Categoria::Logs, p.0.join("d"), Modo::Entradas, None)], &[], AGORA, None);
        let json = serde_json::to_value(&plano).unwrap();
        let item = &json["itens"][0];
        assert_eq!(item["categoria"], "logs");
        assert_eq!(item["confianca"], "media");
        assert_eq!(item["pre_marcado"], false);
        assert!(item.get("origem").is_none());
        assert!(item.get("raiz").is_none());
    }
}
