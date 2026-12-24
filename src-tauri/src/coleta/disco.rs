use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Disk, Disks, ProcessRefreshKind, ProcessesToUpdate, System};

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
    /// MB/s lidos desde a coleta anterior (RN14g); `None` = sem leitura, nunca 0
    pub leitura_mb_s: Option<f64>,
    pub escrita_mb_s: Option<f64>,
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

// PREMISSA: o espaço "liberável" (caches que o macOS apaga quando precisa) muda devagar;
// recalculá-lo a cada 60 s basta. O espaço livre continua lido em toda coleta.
const RELISTAR_A_CADA: Duration = Duration::from_secs(60);

fn precisa_relistar(desde_a_lista: Option<Duration>, volumes_mudaram: bool) -> bool {
    volumes_mudaram || desde_a_lista.is_none_or(|idade| idade >= RELISTAR_A_CADA)
}

/// Lista de discos reaproveitada entre coletas (RN11): no macOS, montá-la do zero
/// pergunta ao sistema o espaço liberável, o que custava ~3% de um núcleo.
#[derive(Default)]
pub struct EstadoDisco {
    disks: Disks,
    liberavel: Vec<u64>, // bytes, na mesma ordem de `disks`
    volumes: Vec<OsString>,
    listado_em: Option<Instant>,
    /// Só para somar `disk_usage()` dos processos (o sysinfo 0.32 não mede por volume)
    processos: System,
    vazao_desde: Option<Instant>,
}

/// MB/s (1 MB = 1.048.576 bytes) de `bytes` lidos em `segundos`; `None` sem tempo válido.
fn mb_por_segundo(bytes: u64, segundos: f64) -> Option<f64> {
    (segundos.is_finite() && segundos > 0.0).then(|| bytes as f64 / 1_048_576.0 / segundos)
}

/// A soma dos processos é da máquina toda: vai só para o maior volume (o "principal" da
/// Visão Geral); os demais continuam sem leitura (RN14g).
fn atribuir_vazao(metricas: &mut [MetricaDisco], leitura: Option<f64>, escrita: Option<f64>) {
    let maior = metricas
        .iter_mut()
        .reduce(|a, b| if b.total_gb > a.total_gb { b } else { a });
    if let Some(m) = maior {
        m.leitura_mb_s = leitura;
        m.escrita_mb_s = escrita;
    }
}

impl EstadoDisco {
    pub fn coletar(&mut self) -> Vec<MetricaDisco> {
        // Disco conectado ou removido aparece na coleta seguinte
        let volumes = volumes_montados();
        let idade = self.listado_em.map(|quando| quando.elapsed());
        // Só o macOS tem o atalho; nos demais a lista é refeita em toda coleta
        let relistar =
            !cfg!(target_os = "macos") || precisa_relistar(idade, volumes != self.volumes);
        if relistar {
            self.disks.refresh_list();
            self.liberavel = self
                .disks
                .iter()
                .map(|d| {
                    // No macOS o sysinfo não conta o espaço liberável; a diferença é ele
                    let disponivel_sysinfo = d.available_space();
                    disponivel_sysinfo.saturating_sub(
                        espaco_livre(d.mount_point()).unwrap_or(disponivel_sysinfo),
                    )
                })
                .collect();
            self.volumes = volumes;
            self.listado_em = Some(Instant::now());
        }

        let mut falhou = false;
        let metricas = self
            .disks
            .iter()
            .zip(&self.liberavel)
            .map(|(d, liberavel)| {
                // Mesma conta do sysinfo: disponível inclui o que o sistema pode liberar
                let disponivel = match espaco_livre(d.mount_point()) {
                    Some(livre) => livre.saturating_add(*liberavel),
                    None => {
                        falhou = cfg!(target_os = "macos");
                        d.available_space()
                    }
                };
                montar_metrica(d, disponivel)
            })
            .collect();
        if falhou {
            self.listado_em = None;
        }
        // PREMISSA: só o APFS (macOS) expõe o mesmo contêiner em mais de um ponto de montagem
        let mut metricas = filtrar_volumes(metricas, cfg!(target_os = "macos"));
        let (leitura, escrita) = self.vazao();
        atribuir_vazao(&mut metricas, leitura, escrita);
        metricas
    }

    /// Bytes lidos e escritos por todos os processos desde a coleta anterior, em MB/s.
    /// A primeira coleta não tem "anterior": devolve `None` em vez de inventar 0.
    fn vazao(&mut self) -> (Option<f64>, Option<f64>) {
        self.processos.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::new().with_disk_usage(),
        );
        let agora = Instant::now();
        let decorrido = self.vazao_desde.replace(agora).map(|antes| (agora - antes).as_secs_f64());
        let Some(segundos) = decorrido else {
            return (None, None);
        };
        let (lidos, escritos) = self.processos.processes().values().fold((0u64, 0u64), |(l, e), p| {
            let uso = p.disk_usage();
            (l.saturating_add(uso.read_bytes), e.saturating_add(uso.written_bytes))
        });
        (mb_por_segundo(lidos, segundos), mb_por_segundo(escritos, segundos))
    }
}

/// Tolerância (GB) entre duas leituras do mesmo contêiner feitas em instantes diferentes.
const TOLERANCIA_USADO_GB: f64 = 0.1;

/// Tira o volume com total 0 (imagem montada, sem espaço) e, no APFS, junta os volumes que
/// dividem o mesmo contêiner ("/" e "/System/Volumes/Data": mesmo total e mesmo usado),
/// ficando com o primeiro da lista.
fn filtrar_volumes(metricas: Vec<MetricaDisco>, juntar_duplicados: bool) -> Vec<MetricaDisco> {
    let mut unicos: Vec<MetricaDisco> = Vec::new();
    for m in metricas.into_iter().filter(|m| m.total_gb > 0.0) {
        let duplicado = juntar_duplicados
            && unicos.iter().any(|u| {
                u.total_gb == m.total_gb && (u.usado_gb - m.usado_gb).abs() < TOLERANCIA_USADO_GB
            });
        if !duplicado {
            unicos.push(m);
        }
    }
    unicos
}

fn montar_metrica(d: &Disk, disponivel: u64) -> MetricaDisco {
    let total = d.total_space();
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
        leitura_mb_s: None,
        escrita_mb_s: None,
    }
}

fn volumes_montados() -> Vec<OsString> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    let mut nomes: Vec<OsString> = std::fs::read_dir("/Volumes")
        .map(|pasta| pasta.flatten().map(|item| item.file_name()).collect())
        .unwrap_or_default();
    nomes.sort();
    nomes
}

/// Espaço livre agora, sem o liberável (leitura barata). `URL` nova a cada vez,
/// porque o CoreFoundation guarda o valor dentro dela.
#[cfg(target_os = "macos")]
fn espaco_livre(montagem: &Path) -> Option<u64> {
    use core_foundation::array::CFArray;
    use core_foundation::base::TCFType;
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_foundation::url::{
        CFURL, CFURLCopyResourcePropertiesForKeys, kCFURLVolumeAvailableCapacityKey,
    };

    let url = CFURL::from_path(montagem, true)?;
    // SAFETY: constante do sistema, que continua dona dela (regra "get")
    let chave = unsafe { CFString::wrap_under_get_rule(kCFURLVolumeAvailableCapacityKey) };
    let chaves = CFArray::from_CFTypes(&[chave.clone()]);
    // SAFETY: URL e lista de chaves válidas durante a chamada
    let valores = unsafe {
        CFURLCopyResourcePropertiesForKeys(
            url.as_concrete_TypeRef(),
            chaves.as_concrete_TypeRef(),
            std::ptr::null_mut(),
        )
    };
    if valores.is_null() {
        return None;
    }
    // SAFETY: "Copy" entrega uma referência nossa, liberada no drop
    let valores: CFDictionary<CFString, core_foundation::base::CFType> =
        unsafe { CFDictionary::wrap_under_create_rule(valores) };
    let livre = valores.find(&chave)?.downcast::<CFNumber>()?.to_i64()?;
    u64::try_from(livre).ok()
}

#[cfg(not(target_os = "macos"))]
fn espaco_livre(_montagem: &Path) -> Option<u64> {
    None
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
            leitura_mb_s: Some(24.0),
            escrita_mb_s: None,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("usado_gb"));
        assert!(json.contains("342.5"));
        assert!(json.contains("\"leitura_mb_s\":24.0"));
        assert!(json.contains("\"escrita_mb_s\":null"));
    }

    fn volume(ponto: &str, usado_gb: f64, total_gb: f64) -> MetricaDisco {
        MetricaDisco {
            nome: ponto.to_string(),
            ponto_montagem: ponto.to_string(),
            usado_gb,
            total_gb,
            uso_pct: 0.0,
            tipo: "SSD".to_string(),
            saude: StatusSaude::Ok,
            leitura_mb_s: None,
            escrita_mb_s: None,
        }
    }

    #[test]
    fn mb_por_segundo_converte_e_recusa_tempo_invalido() {
        assert_eq!(mb_por_segundo(10 * 1_048_576, 2.0), Some(5.0));
        assert_eq!(mb_por_segundo(0, 1.0), Some(0.0));
        assert_eq!(mb_por_segundo(1, 0.0), None);
        assert_eq!(mb_por_segundo(1, -1.0), None);
        assert_eq!(mb_por_segundo(1, f64::NAN), None);
    }

    #[test]
    fn vazao_vai_so_para_o_maior_volume() {
        let mut lista = vec![volume("/", 10.0, 100.0), volume("/dados", 10.0, 500.0), volume("/c", 1.0, 50.0)];
        atribuir_vazao(&mut lista, Some(24.0), Some(3.0));
        assert_eq!(lista[1].leitura_mb_s, Some(24.0));
        assert_eq!(lista[1].escrita_mb_s, Some(3.0));
        assert_eq!(lista[0].leitura_mb_s, None);
        assert_eq!(lista[2].escrita_mb_s, None);
        atribuir_vazao(&mut [], Some(1.0), Some(1.0)); // sem volume não quebra
    }

    #[test]
    fn primeira_coleta_nao_tem_vazao_e_a_segunda_tem() {
        let mut estado = EstadoDisco::default();
        assert_eq!(estado.vazao(), (None, None));
        std::thread::sleep(Duration::from_millis(50));
        let (leitura, escrita) = estado.vazao();
        assert!(leitura.is_some_and(|v| v >= 0.0));
        assert!(escrita.is_some_and(|v| v >= 0.0));
    }

    #[test]
    fn volume_com_total_zero_e_ignorado() {
        let lista = vec![volume("/", 100.0, 228.0), volume("/Volumes/imagem", 0.0, 0.0)];
        let r = filtrar_volumes(lista, false);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].ponto_montagem, "/");
        assert!(filtrar_volumes(Vec::new(), true).is_empty());
    }

    #[test]
    fn apfs_junta_volumes_do_mesmo_conteiner_e_mantem_o_primeiro() {
        let lista = vec![
            volume("/", 224.0, 228.0),
            volume("/System/Volumes/Data", 224.04, 228.0),
            volume("/Volumes/Externo", 224.0, 500.0),
            volume("/Volumes/Outro", 10.0, 228.0),
        ];
        let r = filtrar_volumes(lista.clone(), true);
        let pontos: Vec<_> = r.iter().map(|m| m.ponto_montagem.as_str()).collect();
        assert_eq!(pontos, ["/", "/Volumes/Externo", "/Volumes/Outro"]);
        // fora do macOS nada é juntado
        assert_eq!(filtrar_volumes(lista, false).len(), 4);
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

    #[test]
    fn relista_na_primeira_vez_a_cada_60s_ou_quando_os_volumes_mudam() {
        let s = |n| Some(Duration::from_secs(n));
        assert!(precisa_relistar(None, false));
        assert!(!precisa_relistar(s(1), false));
        assert!(!precisa_relistar(s(59), false));
        assert!(precisa_relistar(s(60), false));
        assert!(precisa_relistar(s(1), true));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn espaco_livre_le_a_raiz_e_recusa_caminho_inexistente() {
        assert!(espaco_livre(Path::new("/")).is_some_and(|livre| livre > 0));
        assert_eq!(espaco_livre(Path::new("/nao-existe-otimizaai")), None);
    }

    // A conta própria (livre + liberável) tem de bater com a leitura completa do sysinfo
    #[cfg(target_os = "macos")]
    #[test]
    fn coleta_reaproveitada_bate_com_a_leitura_completa() {
        let mut estado = EstadoDisco::default();
        estado.coletar();
        let reaproveitada = estado.coletar();
        let completa = Disks::new_with_refreshed_list();
        let raiz = |m: &&MetricaDisco| m.ponto_montagem == "/";
        let lida = reaproveitada.iter().find(raiz).expect("sem o volume raiz");
        let esperado = completa
            .iter()
            .find(|d| d.mount_point() == Path::new("/"))
            .map(|d| montar_metrica(d, d.available_space()))
            .expect("sem o volume raiz");

        assert_eq!(lida.total_gb, esperado.total_gb);
        // Tolerância: outros processos gravam entre as duas leituras
        assert!((lida.usado_gb - esperado.usado_gb).abs() < 1.0);
    }
}
