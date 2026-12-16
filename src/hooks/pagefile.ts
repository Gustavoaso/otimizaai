// Tipos do pagefile (RN24c.3), iguais ao que o Rust devolve em src-tauri/src/pagefile/regras.rs e comandos.rs.

export interface PagefileVisivel {
  tamanho_mb: number
  pico_mb: number
  /** `null`: o Windows não disse se o tamanho é gerenciado pelo sistema */
  gerenciado: boolean | null
  /** 0 a 100; `null` quando não há arquivo de paginação */
  percentual_pico: number | null
}

export type ResultadoPagefile =
  | { estado: 'lido'; pagefile: PagefileVisivel }
  | { estado: 'so_windows' }
  | { estado: 'erro'; motivo: string; termo: string }

/** MB -> "8,0" (GB com uma casa, vírgula) */
export function formatarGb(mb: number): string {
  return (mb / 1024).toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 })
}

function pagefileValido(valor: unknown): boolean {
  if (typeof valor !== 'object' || valor === null) return false
  const p = valor as Record<string, unknown>
  return (
    typeof p.tamanho_mb === 'number' &&
    typeof p.pico_mb === 'number' &&
    (p.gerenciado === null || typeof p.gerenciado === 'boolean') &&
    (p.percentual_pico === null || typeof p.percentual_pico === 'number')
  )
}

export function resultadoValido(valor: unknown): valor is ResultadoPagefile {
  if (typeof valor !== 'object' || valor === null) return false
  const v = valor as { estado?: unknown; pagefile?: unknown; motivo?: unknown; termo?: unknown }
  if (v.estado === 'lido') return pagefileValido(v.pagefile)
  if (v.estado === 'erro') return typeof v.motivo === 'string' && typeof v.termo === 'string'
  return v.estado === 'so_windows'
}
