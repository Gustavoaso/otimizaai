import { invoke } from '@tauri-apps/api/core'

export interface PontoHistorico {
  timestamp: number
  valor: number
}

export async function getHistorico(tipo: string, ultimosSegundos: number): Promise<PontoHistorico[]> {
  try {
    return await invoke<PontoHistorico[]>('get_historico', {
      tipo,
      ultimos_segundos: ultimosSegundos,
    })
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
