import { invoke } from '@tauri-apps/api/core'

export interface PontoHistorico {
  timestamp: number
  valor: number
}

// Lança em caso de falha, para a tela distinguir "indisponível" de "sem histórico".
// O Tauri 2 espera os argumentos do command em camelCase (ultimos_segundos no Rust).
export function consultarHistorico(tipo: string, ultimosSegundos: number): Promise<PontoHistorico[]> {
  return invoke<PontoHistorico[]>('get_historico', { tipo, ultimosSegundos })
}

export async function getHistorico(tipo: string, ultimosSegundos: number): Promise<PontoHistorico[]> {
  try {
    return await consultarHistorico(tipo, ultimosSegundos)
  } catch {
    return []
  }
}

export async function registrarMetrica(tipo: string, valor: number): Promise<void> {
  try {
    await invoke('registrar_metrica', { tipo, valor })
  } catch {
    // silencia em dev web
  }
}
