import { invoke } from '@tauri-apps/api/core'

// Resumo de uma hora cheia (fuso local) das últimas 24 h; RN28.8
export interface HoraHistorico {
  hora: number // Unix timestamp (segundos) do início da hora
  media: number
  minimo: number
  maximo: number
  amostras: number
  incompleta: boolean
}

// Lança em caso de falha (tipo recusado ou banco), para a tela distinguir "indisponível" de "sem histórico".
export function consultarHistoricoHoras(tipo: string): Promise<HoraHistorico[]> {
  return invoke<HoraHistorico[]>('get_historico_horas', { tipo })
}
