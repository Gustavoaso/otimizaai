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
