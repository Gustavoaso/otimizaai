use serde::{Deserialize, Serialize};
use sysinfo::{Disk, Disks};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum StatusSaude {
    Ok,
    Warn,
    Crit,
    Desconhecido,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricaDisco {
    pub nome: String,
    pub ponto_montagem: String,
    pub usado_gb: f64,
    pub total_gb: f64,
    pub uso_pct: f32,
    pub tipo: String,          // "SSD", "HDD", "NVMe", "Desconhecido"
    pub saude: StatusSaude,
}

fn tipo_disco(disk: &Disk) -> String {
    match disk.kind() {
        sysinfo::DiskKind::SSD => "SSD".to_string(),
        sysinfo::DiskKind::HDD => "HDD".to_string(),
        _ => "Desconhecido".to_string(),
    }
}

fn saude_disco(uso_pct: f32) -> StatusSaude {
    // PREMISSA: saúde derivada do uso (S.M.A.R.T. real fica para Fase 4)
    if uso_pct >= 95.0 {
        StatusSaude::Crit
    } else if uso_pct >= 80.0 {
        StatusSaude::Warn
    } else {
        StatusSaude::Ok
    }
}

pub fn coletar() -> Vec<MetricaDisco> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .iter()
        .map(|d| {
            let total = d.total_space();
            let disponivel = d.available_space();
            let usado = total.saturating_sub(disponivel);
            let total_gb = total as f64 / 1_073_741_824.0;
            let usado_gb = usado as f64 / 1_073_741_824.0;
            let uso_pct = if total > 0 {
                (usado as f32 / total as f32) * 100.0
            } else {
                0.0
            };
            MetricaDisco {
                nome: d.name().to_string_lossy().to_string(),
                ponto_montagem: d.mount_point().to_string_lossy().to_string(),
                usado_gb,
                total_gb,
                uso_pct,
                tipo: tipo_disco(d),
                saude: saude_disco(uso_pct),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrica_disco_serializa() {
        let m = MetricaDisco {
            nome: "disk0".to_string(),
            ponto_montagem: "/".to_string(),
            usado_gb: 342.5,
            total_gb: 500.0,
            uso_pct: 68.5,
            tipo: "SSD".to_string(),
            saude: StatusSaude::Ok,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("usado_gb"));
        assert!(json.contains("342.5"));
    }

    #[test]
    fn saude_crit_acima_95() {
        assert_eq!(saude_disco(96.0), StatusSaude::Crit);
    }

    #[test]
    fn saude_warn_entre_80_e_95() {
        assert_eq!(saude_disco(85.0), StatusSaude::Warn);
    }

    #[test]
    fn saude_ok_abaixo_80() {
        assert_eq!(saude_disco(60.0), StatusSaude::Ok);
    }
}
