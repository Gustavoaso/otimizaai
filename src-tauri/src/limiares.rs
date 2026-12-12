//! Limiares Críticos editáveis (RN18): faixas, validação e persistência. O limite de Atenção
//! (Warn) é fixo; o Health Score (health.rs) não usa estes valores.

use crate::historico::db::Db;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limiares {
    pub cpu_uso: f32,
    pub cpu_temperatura: f32,
    pub gpu_temperatura: f32,
    pub ram_uso: f32,
    pub disco_uso: f32,
}

// Padrões da RN18; a UI repete os mesmos em regras-detalhe.ts (um teste confere)
pub const PADRAO: Limiares = Limiares {
    cpu_uso: 90.0,
    cpu_temperatura: 85.0,
    gpu_temperatura: 85.0,
    ram_uso: 90.0,
    disco_uso: 95.0,
};

impl Default for Limiares {
    fn default() -> Self {
        PADRAO
    }
}

struct Campo {
    chave: &'static str,
    rotulo: &'static str,
    unidade: &'static str,
    min: f32,
    max: f32,
    // Limite de Atenção, fixo: o Crítico precisa ficar acima dele
    aviso: f32,
}

// Mesma ordem de `valores`/`de_valores`
const CAMPOS: [Campo; 5] = [
    Campo { chave: "limiar_critico_cpu_uso", rotulo: "CPU — uso", unidade: "%", min: 50.0, max: 100.0, aviso: 75.0 },
    Campo { chave: "limiar_critico_cpu_temperatura", rotulo: "CPU — temperatura", unidade: "°C", min: 60.0, max: 100.0, aviso: 70.0 },
    Campo { chave: "limiar_critico_gpu_temperatura", rotulo: "GPU — temperatura", unidade: "°C", min: 60.0, max: 100.0, aviso: 70.0 },
    Campo { chave: "limiar_critico_ram_uso", rotulo: "RAM — uso", unidade: "%", min: 50.0, max: 100.0, aviso: 75.0 },
    Campo { chave: "limiar_critico_disco_uso", rotulo: "Disco — uso", unidade: "%", min: 50.0, max: 100.0, aviso: 80.0 },
];

impl Limiares {
    fn valores(&self) -> [f32; 5] {
        [self.cpu_uso, self.cpu_temperatura, self.gpu_temperatura, self.ram_uso, self.disco_uso]
    }

    fn de_valores([cpu_uso, cpu_temperatura, gpu_temperatura, ram_uso, disco_uso]: [f32; 5]) -> Self {
        Limiares { cpu_uso, cpu_temperatura, gpu_temperatura, ram_uso, disco_uso }
    }

    /// Mensagem pronta para a tela (RN14): a causa e o que digitar
    pub fn validar(&self) -> Result<(), String> {
        for (campo, valor) in CAMPOS.iter().zip(self.valores()) {
            let Campo { rotulo, unidade: u, min, max, aviso, .. } = campo;
            if !valor.is_finite() || valor.fract() != 0.0 {
                return Err(format!("{rotulo}: informe um número inteiro entre {min:.0}{u} e {max:.0}{u}."));
            }
            if valor < *min || valor > *max {
                return Err(format!(
                    "{rotulo}: o limite crítico deve ficar entre {min:.0}{u} e {max:.0}{u}. Digite um valor dentro dessa faixa."
                ));
            }
            if valor <= *aviso {
                return Err(format!(
                    "{rotulo}: o limite crítico precisa ser maior que o de atenção ({aviso:.0}{u}). Digite um valor acima de {aviso:.0}{u}."
                ));
            }
        }
        Ok(())
    }
}

/// Lê do banco; ausente, ilegível ou fora da regra volta ao padrão, nunca impede o app de abrir
pub fn carregar(db: &Db) -> Limiares {
    let mut valores = PADRAO.valores();
    for (valor, campo) in valores.iter_mut().zip(&CAMPOS) {
        let guardado = db.ler_config(campo.chave).ok().flatten().and_then(|t| t.parse::<f32>().ok());
        *valor = guardado.unwrap_or(*valor);
    }
    let lidos = Limiares::de_valores(valores);
    if lidos.validar().is_ok() { lidos } else { PADRAO }
}

/// Valida e grava os cinco valores de uma vez
pub fn salvar(db: &Db, limiares: &Limiares) -> Result<(), String> {
    limiares.validar()?;
    let pares: Vec<(&str, String)> =
        CAMPOS.iter().zip(limiares.valores()).map(|(c, v)| (c.chave, format!("{v:.0}"))).collect();
    db.gravar_configs(&pares).map_err(|e| {
        format!("Não foi possível guardar os limites ({e}). Verifique o espaço em disco e tente de novo.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    fn com(ajuste: impl FnOnce(&mut Limiares)) -> Limiares {
        let mut l = PADRAO;
        ajuste(&mut l);
        l
    }

    #[test]
    fn padrao_e_valido() {
        assert_eq!(PADRAO.validar(), Ok(()));
    }

    #[test]
    fn aceita_os_extremos_validos_de_cada_faixa() {
        // Uso: 76 (logo acima do Warn) a 100; temperatura: 71 a 100
        let minimos = Limiares { cpu_uso: 76.0, cpu_temperatura: 71.0, gpu_temperatura: 71.0, ram_uso: 76.0, disco_uso: 81.0 };
        let maximos = Limiares { cpu_uso: 100.0, cpu_temperatura: 100.0, gpu_temperatura: 100.0, ram_uso: 100.0, disco_uso: 100.0 };
        assert_eq!(minimos.validar(), Ok(()));
        assert_eq!(maximos.validar(), Ok(()));
    }

    #[test]
    fn recusa_fora_da_faixa_com_o_motivo() {
        let erro = com(|l| l.cpu_uso = 101.0).validar().unwrap_err();
        assert_eq!(erro, "CPU — uso: o limite crítico deve ficar entre 50% e 100%. Digite um valor dentro dessa faixa.");
        let erro = com(|l| l.gpu_temperatura = 59.0).validar().unwrap_err();
        assert!(erro.starts_with("GPU — temperatura: o limite crítico deve ficar entre 60°C e 100°C"));
        assert!(com(|l| l.ram_uso = 49.0).validar().is_err());
        assert!(com(|l| l.disco_uso = 100.5).validar().is_err());
    }

    #[test]
    fn recusa_igual_ou_abaixo_do_warn() {
        for (limiares, esperado) in [
            (com(|l| l.cpu_uso = 75.0), "CPU — uso: o limite crítico precisa ser maior que o de atenção (75%)"),
            (com(|l| l.cpu_temperatura = 70.0), "CPU — temperatura: o limite crítico precisa ser maior que o de atenção (70°C)"),
            (com(|l| l.disco_uso = 60.0), "Disco — uso: o limite crítico precisa ser maior que o de atenção (80%)"),
        ] {
            assert!(limiares.validar().unwrap_err().starts_with(esperado), "{esperado}");
        }
    }

    #[test]
    fn recusa_valor_que_nao_e_numero_inteiro() {
        for ruim in [f32::NAN, f32::INFINITY, 90.5] {
            let erro = com(|l| l.ram_uso = ruim).validar().unwrap_err();
            assert_eq!(erro, "RAM — uso: informe um número inteiro entre 50% e 100%.");
        }
    }

    #[test]
    fn sem_nada_guardado_vale_o_padrao() {
        assert_eq!(carregar(&db()), PADRAO);
    }

    #[test]
    fn salvar_e_carregar_de_volta() {
        let db = db();
        let novos = Limiares { cpu_uso: 80.0, cpu_temperatura: 75.0, gpu_temperatura: 90.0, ram_uso: 85.0, disco_uso: 99.0 };
        salvar(&db, &novos).unwrap();
        assert_eq!(carregar(&db), novos);
    }

    #[test]
    fn salvar_invalido_nao_grava_nada() {
        let db = db();
        assert!(salvar(&db, &com(|l| l.cpu_uso = 10.0)).is_err());
        assert_eq!(db.ler_config("limiar_critico_cpu_uso").unwrap(), None);
    }

    #[test]
    fn vale_depois_de_reabrir_o_banco_e_o_banco_antigo_ganha_a_tabela() {
        let caminho = std::env::temp_dir().join(format!("otimizaai-teste-limiares-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&caminho);
        // Banco "antigo": só a tabela de histórico, sem `configuracao`
        rusqlite::Connection::open(&caminho)
            .unwrap()
            .execute_batch("CREATE TABLE metricas (id INTEGER PRIMARY KEY AUTOINCREMENT, timestamp INTEGER NOT NULL, tipo TEXT NOT NULL, valor REAL NOT NULL); INSERT INTO metricas (timestamp, tipo, valor) VALUES (1, 'cpu_uso', 7);")
            .unwrap();
        let novos = com(|l| l.ram_uso = 80.0);

        salvar(&Db::abrir(&caminho).unwrap(), &novos).unwrap();
        let reaberto = Db::abrir(&caminho).unwrap();
        let lidos = carregar(&reaberto);
        let historico = reaberto.consultar("cpu_uso", i64::MAX / 2).unwrap().len();
        drop(reaberto);
        for sufixo in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{sufixo}", caminho.display()));
        }

        assert_eq!(lidos, novos);
        assert_eq!(historico, 1);
    }

    #[test]
    fn valor_guardado_estragado_volta_ao_padrao() {
        let db = db();
        db.gravar_configs(&[("limiar_critico_cpu_uso", "abc".into())]).unwrap();
        assert_eq!(carregar(&db), PADRAO);
        db.gravar_configs(&[("limiar_critico_cpu_uso", "10".into())]).unwrap();
        assert_eq!(carregar(&db), PADRAO);
    }

    // A UI tem os mesmos números: um teste confere para tela e notificação não divergirem
    #[test]
    fn numeros_iguais_aos_da_ui() {
        let ui = include_str!("../../src/components/Detalhe/regras-detalhe.ts");
        let bloco = |nome: &str| {
            let inicio = ui.find(nome).unwrap_or_else(|| panic!("{nome} não existe na UI"));
            let resto = &ui[inicio..];
            &resto[..resto.find('}').unwrap()]
        };
        let (aviso, padrao, faixas) = (bloco("AVISO_FIXO"), bloco("CRITICO_PADRAO"), bloco("FAIXAS_CRITICO"));
        let chaves = ["cpuUso", "cpuTemperatura", "gpuTemperatura", "ramUso", "discoUso"];
        for ((chave, campo), padrao_rust) in chaves.iter().zip(&CAMPOS).zip(PADRAO.valores()) {
            assert!(aviso.contains(&format!("{chave}: {:.0},", campo.aviso)), "aviso de {chave}");
            assert!(padrao.contains(&format!("{chave}: {padrao_rust:.0},")), "padrão de {chave}");
            assert!(faixas.contains(&format!("{chave}: [{:.0}, {:.0}],", campo.min, campo.max)), "faixa de {chave}");
        }
    }
}
