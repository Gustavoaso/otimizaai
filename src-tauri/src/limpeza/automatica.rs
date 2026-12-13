//! Limpeza automática (RN23b.9, D-042): desligada por padrão; modo "Só aviso". Aos sábados às 10:00,
//! com o app aberto, soma só os itens Alta e, se passar do limite, avisa. Não monta lista e nunca
//! apaga: apagar exige abrir a tela Limpeza e confirmar.

use crate::historico::db::Db;
use serde::{Deserialize, Serialize};

// PREMISSA: semanal, sábado 10:00, limite de 1.000 MB (RN23b.9). Confirmar com: dono
pub const LIMITE_PADRAO_MB: u32 = 1_000;
/// 0 = domingo ... 6 = sábado
pub const DIA_DO_AVISO: u8 = 6;
pub const HORA_DO_AVISO: u8 = 10;
pub const MINUTO_DO_AVISO: u8 = 0;
// PREMISSA: o limite editável vai de 100 MB a 100.000 MB. Confirmar com: dono
pub const LIMITE_MINIMO_MB: u32 = 100;
pub const LIMITE_MAXIMO_MB: u32 = 100_000;

const CHAVE_ATIVA: &str = "limpeza_auto_ativa";
const CHAVE_LIMITE: &str = "limpeza_auto_limite_mb";
const CHAVE_ULTIMO_AVISO: &str = "limpeza_auto_ultimo_aviso";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModoAutomatico {
    SoAviso,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigAutomatica {
    pub ativa: bool,
    pub modo: ModoAutomatico,
    pub limite_mb: u32,
}

impl Default for ConfigAutomatica {
    fn default() -> Self {
        ConfigAutomatica { ativa: false, modo: ModoAutomatico::SoAviso, limite_mb: LIMITE_PADRAO_MB }
    }
}

/// Hora local de quem chama (o backend não tem fuso horário próprio)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct AgoraLocal {
    /// 0 = domingo ... 6 = sábado
    pub dia_semana: u8,
    pub hora: u8,
    pub minuto: u8,
    /// Data como número AAAAMMDD, para não avisar duas vezes no mesmo dia
    pub data: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvisoLimpeza {
    pub titulo: String,
    pub texto: String,
}

pub fn validar(config: &ConfigAutomatica) -> Result<(), String> {
    if !(LIMITE_MINIMO_MB..=LIMITE_MAXIMO_MB).contains(&config.limite_mb) {
        return Err(format!("O limite precisa estar entre {LIMITE_MINIMO_MB} e {LIMITE_MAXIMO_MB} MB."));
    }
    Ok(())
}

/// Valor guardado inválido volta ao padrão, sem derrubar a tela
pub fn carregar(db: &Db) -> ConfigAutomatica {
    let ativa = db.ler_config(CHAVE_ATIVA).ok().flatten().is_some_and(|v| v == "1");
    let limite_mb = db
        .ler_config(CHAVE_LIMITE)
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .filter(|v| (LIMITE_MINIMO_MB..=LIMITE_MAXIMO_MB).contains(v))
        .unwrap_or(LIMITE_PADRAO_MB);
    ConfigAutomatica { ativa, modo: ModoAutomatico::SoAviso, limite_mb }
}

pub fn salvar(db: &Db, config: &ConfigAutomatica) -> Result<(), String> {
    validar(config)?;
    db.gravar_configs(&[
        (CHAVE_ATIVA, if config.ativa { "1" } else { "0" }.to_string()),
        (CHAVE_LIMITE, config.limite_mb.to_string()),
    ])
    .map_err(|e| format!("Não foi possível guardar a configuração: {e}"))
}

pub fn ultimo_aviso(db: &Db) -> Option<u32> {
    db.ler_config(CHAVE_ULTIMO_AVISO).ok().flatten().and_then(|v| v.parse().ok())
}

pub fn registrar_aviso(db: &Db, data: u32) -> Result<(), String> {
    db.gravar_configs(&[(CHAVE_ULTIMO_AVISO, data.to_string())]).map_err(|e| e.to_string())
}

/// Já passou do sábado 10:00 de hoje e ainda não houve verificação neste dia?
pub fn e_hora_do_aviso(agora: &AgoraLocal, ultimo_aviso: Option<u32>) -> bool {
    agora.dia_semana == DIA_DO_AVISO
        && (agora.hora, agora.minuto) >= (HORA_DO_AVISO, MINUTO_DO_AVISO)
        && ultimo_aviso != Some(agora.data)
}

/// Avisa só se ligada e se a soma dos itens Alta passar (estritamente) do limite
pub fn deve_notificar(config: &ConfigAutomatica, bytes_alta: u64) -> Option<AvisoLimpeza> {
    if !config.ativa || bytes_alta <= config.limite_mb as u64 * 1_000_000 {
        return None;
    }
    Some(AvisoLimpeza {
        titulo: "Limpeza de disco".into(),
        texto: format!(
            "Há {} para limpar. Abra a Limpeza para revisar; nada é apagado sem a sua confirmação.",
            super::tipos::formatar_mb(bytes_alta)
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn db() -> Db {
        Db::abrir(Path::new(":memory:")).unwrap()
    }

    fn ligada() -> ConfigAutomatica {
        ConfigAutomatica { ativa: true, ..Default::default() }
    }

    #[test]
    fn padrao_desligada_so_aviso_1000_mb() {
        let c = carregar(&db());
        assert_eq!(c, ConfigAutomatica { ativa: false, modo: ModoAutomatico::SoAviso, limite_mb: 1_000 });
    }

    #[test]
    fn config_salva_vale_ao_reabrir_o_banco() {
        let db = db();
        salvar(&db, &ConfigAutomatica { ativa: true, modo: ModoAutomatico::SoAviso, limite_mb: 2_500 }).unwrap();
        let c = carregar(&db);
        assert_eq!((c.ativa, c.limite_mb), (true, 2_500));
    }

    #[test]
    fn limite_fora_da_faixa_e_recusado_e_nao_muda_nada() {
        let db = db();
        for limite_mb in [0, 99, 100_001, u32::MAX] {
            assert!(salvar(&db, &ConfigAutomatica { limite_mb, ..ligada() }).is_err(), "{limite_mb}");
        }
        assert_eq!(carregar(&db), ConfigAutomatica::default());
        for limite_mb in [100, 100_000] {
            assert!(salvar(&db, &ConfigAutomatica { limite_mb, ..ligada() }).is_ok());
        }
    }

    #[test]
    fn valor_guardado_invalido_volta_ao_padrao() {
        let db = db();
        db.gravar_configs(&[(CHAVE_LIMITE, "abc".into()), (CHAVE_ATIVA, "talvez".into())]).unwrap();
        assert_eq!(carregar(&db), ConfigAutomatica::default());
    }

    #[test]
    fn notifica_so_acima_do_limite_de_1000_mb() {
        let mb = 1_000_000u64;
        assert_eq!(deve_notificar(&ligada(), 999 * mb), None);
        assert_eq!(deve_notificar(&ligada(), 1_000 * mb), None, "exatamente o limite não passa dele");
        let aviso = deve_notificar(&ligada(), 1_000 * mb + 1).unwrap();
        assert!(aviso.texto.contains("1.000,0 MB"));
        assert!(aviso.texto.contains("nada é apagado"));
        assert!(deve_notificar(&ligada(), 5_000 * mb).unwrap().texto.contains("5.000,0 MB"));
    }

    #[test]
    fn desligada_nunca_notifica() {
        assert_eq!(deve_notificar(&ConfigAutomatica::default(), u64::MAX), None);
    }

    #[test]
    fn limite_editado_muda_a_decisao() {
        let c = ConfigAutomatica { limite_mb: 200, ..ligada() };
        assert!(deve_notificar(&c, 201_000_000).is_some());
        assert!(deve_notificar(&c, 199_000_000).is_none());
    }

    fn agora(dia_semana: u8, hora: u8, minuto: u8, data: u32) -> AgoraLocal {
        AgoraLocal { dia_semana, hora, minuto, data }
    }

    #[test]
    fn so_no_sabado_a_partir_das_10h_e_uma_vez_por_dia() {
        assert!(e_hora_do_aviso(&agora(6, 10, 0, 20261219), None));
        assert!(e_hora_do_aviso(&agora(6, 15, 30, 20261219), Some(20261212)), "app aberto depois das 10:00");
        assert!(!e_hora_do_aviso(&agora(6, 9, 59, 20261219), None));
        assert!(!e_hora_do_aviso(&agora(5, 10, 0, 20261218), None));
        assert!(!e_hora_do_aviso(&agora(0, 10, 0, 20261220), None));
        assert!(!e_hora_do_aviso(&agora(6, 11, 0, 20261219), Some(20261219)), "já verificou hoje");
    }

    #[test]
    fn ultimo_aviso_e_guardado() {
        let db = db();
        assert_eq!(ultimo_aviso(&db), None);
        registrar_aviso(&db, 20261219).unwrap();
        assert_eq!(ultimo_aviso(&db), Some(20261219));
    }
}
