//! Uso da CPU pelo `NtQuerySystemInformation` (classe SystemProcessorPerformanceInformation), o
//! mesmo contador de tempo do kernel que o Gerenciador de Tarefas usa. Não depende dos contadores
//! de desempenho (PDH/WMI), que em alguns Windows estão corrompidos (erro 0x80041017). O cálculo
//! é puro e testado em qualquer sistema; só a chamada ao sistema é do Windows.

use super::cpu_alternativa::UsoWmi;

/// Tempos acumulados de um núcleo lógico (unidades de 100 ns). `kernel` já inclui o `idle`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Amostra {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

fn uso_de(antes: &Amostra, agora: &Amostra) -> Option<f32> {
    let total = agora.kernel.checked_sub(antes.kernel)? + agora.user.checked_sub(antes.user)?;
    if total == 0 {
        return None;
    }
    let idle = agora.idle.checked_sub(antes.idle)?.min(total);
    Some(((total - idle) as f64 * 100.0 / total as f64) as f32)
}

/// Uso entre duas leituras. `None` se o número de núcleos mudou ou nenhum tempo passou
pub fn calcular(antes: &[Amostra], agora: &[Amostra]) -> Option<UsoWmi> {
    if antes.is_empty() || antes.len() != agora.len() {
        return None;
    }
    let nucleos: Vec<f32> = antes.iter().zip(agora).map(|(a, b)| uso_de(a, b)).collect::<Option<_>>()?;
    let total = nucleos.iter().sum::<f32>() / nucleos.len() as f32;
    Some(UsoWmi { total, nucleos })
}

#[cfg(windows)]
mod windows_impl {
    use super::{calcular, Amostra};
    use crate::coleta::cpu_alternativa::UsoWmi;
    use std::sync::Mutex;

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(classe: u32, buffer: *mut u8, tamanho: u32, retorno: *mut u32) -> i32;
    }

    const CLASSE_DESEMPENHO_DO_PROCESSADOR: u32 = 8;
    /// SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION: 48 bytes; Idle, Kernel e User são os 3 primeiros i64
    const TAMANHO_ENTRADA: usize = 48;
    const MAX_NUCLEOS: usize = 256;

    static ANTERIOR: Mutex<Option<Vec<Amostra>>> = Mutex::new(None);

    fn ler_amostras() -> Result<Vec<Amostra>, String> {
        let mut buffer = vec![0u8; TAMANHO_ENTRADA * MAX_NUCLEOS];
        let mut retorno = 0u32;
        // SAFETY: o buffer tem o tamanho informado e vive durante a chamada
        let status = unsafe {
            NtQuerySystemInformation(
                CLASSE_DESEMPENHO_DO_PROCESSADOR,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut retorno,
            )
        };
        if status < 0 {
            return Err(format!("NtQuerySystemInformation falhou: NTSTATUS 0x{:08X}", status as u32));
        }
        let le = |entrada: &[u8], desloc: usize| {
            i64::from_le_bytes(entrada[desloc..desloc + 8].try_into().unwrap_or([0; 8])).max(0) as u64
        };
        Ok(buffer[..(retorno as usize).min(buffer.len())]
            .chunks_exact(TAMANHO_ENTRADA)
            .map(|e| Amostra { idle: le(e, 0), kernel: le(e, 8), user: le(e, 16) })
            .collect())
    }

    /// Lê agora e calcula contra a leitura anterior. A primeira chamada só guarda a base (Err)
    pub fn ler() -> Result<UsoWmi, String> {
        let agora = ler_amostras()?;
        let mut anterior = ANTERIOR.lock().unwrap_or_else(|e| e.into_inner());
        let uso = anterior.as_deref().and_then(|antes| calcular(antes, &agora));
        *anterior = Some(agora);
        uso.ok_or_else(|| "aguardando a segunda leitura do kernel".to_string())
    }
}

#[cfg(windows)]
pub use windows_impl::ler;

#[cfg(not(windows))]
pub fn ler() -> Result<UsoWmi, String> {
    Err("leitura do kernel só no Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(idle: u64, kernel: u64, user: u64) -> Amostra {
        Amostra { idle, kernel, user }
    }

    #[test]
    fn uso_e_a_parte_nao_ociosa_do_intervalo() {
        // intervalo de 100: kernel +60 (idle +50), user +40 → 50 ocioso, 50 ocupado
        let u = calcular(&[a(0, 0, 0), a(0, 0, 0)], &[a(50, 60, 40), a(100, 100, 0)]).unwrap();
        assert_eq!(u.nucleos, vec![50.0, 0.0]);
        assert_eq!(u.total, 25.0);
    }

    #[test]
    fn sem_tempo_decorrido_ou_nucleos_diferentes_nao_ha_leitura() {
        assert_eq!(calcular(&[a(1, 2, 3)], &[a(1, 2, 3)]), None);
        assert_eq!(calcular(&[a(1, 2, 3)], &[a(1, 2, 3), a(1, 2, 3)]), None);
        assert_eq!(calcular(&[], &[]), None);
    }

    #[test]
    fn contador_que_volta_atras_nao_vira_valor() {
        assert_eq!(calcular(&[a(10, 20, 20)], &[a(5, 10, 10)]), None);
    }
}
