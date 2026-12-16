// Tipos do ping (RN08a), iguais ao que o Rust devolve em src-tauri/src/rede_ativa/comandos.rs e regras.rs.
// O destino (speed.cloudflare.com) é fixo no Rust: a tela só mostra o nome, nunca o envia.

export const DESTINO_PING = 'speed.cloudflare.com'

export interface ResumoPing {
  mediana_ms: number | null
  jitter_ms: number | null
  perda_pct: number
  amostras: number
  respondidas: number
}

export type ResultadoPing =
  | { estado: 'concluido'; resumo: ResumoPing }
  | { estado: 'sem_resposta'; resumo: ResumoPing }
  | { estado: 'cancelado' }

const numeroOuNulo = (v: unknown) => v === null || typeof v === 'number'

function resumoValido(valor: unknown): valor is ResumoPing {
  if (typeof valor !== 'object' || valor === null) return false
  const r = valor as Record<string, unknown>
  return (
    numeroOuNulo(r.mediana_ms) &&
    numeroOuNulo(r.jitter_ms) &&
    typeof r.perda_pct === 'number' &&
    typeof r.amostras === 'number' &&
    typeof r.respondidas === 'number'
  )
}

export function resultadoPingValido(valor: unknown): valor is ResultadoPing {
  if (typeof valor !== 'object' || valor === null) return false
  const v = valor as { estado?: unknown; resumo?: unknown }
  if (v.estado === 'concluido') return resumoValido(v.resumo) && v.resumo.mediana_ms !== null
  if (v.estado === 'sem_resposta') return resumoValido(v.resumo)
  return v.estado === 'cancelado'
}

/** Milissegundos: uma casa abaixo de 10, inteiro a partir daí ("3,4 ms", "18 ms") */
export function formatarMs(ms: number): string {
  const casas = ms < 10 ? 1 : 0
  return `${ms.toLocaleString('pt-BR', { minimumFractionDigits: casas, maximumFractionDigits: casas })} ms`
}

export function formatarPerda(pct: number): string {
  return `${pct.toLocaleString('pt-BR', { maximumFractionDigits: 1 })} %`
}

// Speed test de download (RN08a, D-061): iguais ao `ResultadoDownload` de rede_ativa/comandos.rs
export type ResultadoDownload =
  | { estado: 'concluido'; mbps: number; bytes: number; segundos: number; acima_de: boolean }
  | { estado: 'indisponivel' }
  | { estado: 'cancelado' }

export function resultadoDownloadValido(valor: unknown): valor is ResultadoDownload {
  if (typeof valor !== 'object' || valor === null) return false
  const v = valor as Record<string, unknown>
  if (v.estado === 'concluido') {
    return (
      typeof v.mbps === 'number' &&
      Number.isFinite(v.mbps) &&
      typeof v.bytes === 'number' &&
      typeof v.segundos === 'number' &&
      typeof v.acima_de === 'boolean'
    )
  }
  return v.estado === 'indisponivel' || v.estado === 'cancelado'
}

/** Mbps: duas casas abaixo de 10, uma a partir daí ("0,41", "287,6") */
export function formatarMbps(mbps: number): string {
  const casas = mbps < 10 ? 2 : 1
  return `${mbps.toLocaleString('pt-BR', { minimumFractionDigits: casas, maximumFractionDigits: casas })} Mbps`
}

/** Megabytes decimais (como o Mbps): "61 MB", "0,4 MB" */
export function formatarMb(bytes: number): string {
  const mb = bytes / 1_000_000
  return `${mb.toLocaleString('pt-BR', { maximumFractionDigits: mb < 10 ? 1 : 0 })} MB`
}

export function formatarSegundos(s: number): string {
  return `${s.toLocaleString('pt-BR', { maximumFractionDigits: s < 10 ? 1 : 0 })} s`
}
