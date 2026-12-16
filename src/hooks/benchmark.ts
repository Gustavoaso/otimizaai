// Tipos e regras puras do Benchmark de FPS (RN25). Os nomes espelham o que o Rust devolve
// (src-tauri/src/jogos/benchmark.rs e armazenamento.rs): snake_case.

export type Momento = 'antes' | 'depois'

export interface UltimaMedicao {
  criado_em: number
  media_fps: number
}

export interface JogoBenchmark {
  id: string
  nome: string
  steam_app_id: number | null
  genero: string
  ano: number
  loja: string
  em_execucao: boolean
  bloqueio_anticheat: string | null
  ultima: UltimaMedicao | null
}

export interface Medicao {
  jogo_id: string
  momento: Momento
  criado_em: number
  duracao_s: number
  quadros: number
  media_fps: number
  low1_fps: number
  frame_time_ms: number
  serie_ms: number[]
  faixa_min: number | null
  faixa_max: number | null
}

export interface AntesDepois {
  antes: Medicao
  depois: Medicao | null
}

export type Progresso =
  | { fase: 'ocioso' }
  | { fase: 'medindo'; jogo_id: string; momento: Momento; decorrido_s: number; duracao_s: number; quadros: number; fps_agora: number | null }
  | { fase: 'concluida'; medicao: Medicao }
  | { fase: 'interrompida'; jogo_id: string; aos_s: number; motivo: string }

export type SituacaoPresentMon = 'ok' | 'ausente' | 'divergente' | 'ilegivel'

export interface StatusPresentMon {
  situacao: SituacaoPresentMon
  versao: string
}

export type SituacaoFaixa = 'dentro' | 'acima' | 'abaixo'

export interface LinhaPrecisao {
  jogo_id: string
  jogo_nome: string
  faixa_min: number
  faixa_max: number
  medido_fps: number
  situacao: SituacaoFaixa
  erro_pct: number
}

export interface Precisao {
  jogos_medidos: number
  dentro_da_faixa: number
  erro_medio_pct: number | null
  linhas: LinhaPrecisao[]
}

export const ROTULO_SITUACAO_FAIXA: Record<SituacaoFaixa, string> = {
  dentro: 'Dentro da faixa',
  acima: 'Acima da faixa',
  abaixo: 'Abaixo da faixa',
}

// PREMISSA: variação de até 2% é ruído de medição e não conta como melhora nem piora; confirmar com: dono
export const LIMIAR_RUIDO_PCT = 2

/** Variação em % de `antes` para `depois` (positivo = subiu); `null` com valor inválido ou `antes` zerado */
export function variacaoPct(antes: number, depois: number): number | null {
  if (!Number.isFinite(antes) || !Number.isFinite(depois) || antes <= 0) return null
  return ((depois - antes) / antes) * 100
}

/** "+19%", "-16%", "0%": sinal sempre à vista, para não depender da seta nem da cor */
export function textoVariacao(pct: number | null): string {
  if (pct === null) return '—'
  const inteiro = Math.round(pct)
  return `${inteiro > 0 ? '+' : ''}${inteiro}%`
}

export type VeredictoMedicao = 'melhorou' | 'sem_mudanca' | 'piorou'

/** Julga pela média de FPS: é o número que a pessoa entende */
export function veredictoDaMedicao(par: { antes: Medicao; depois: Medicao }): VeredictoMedicao | null {
  const v = variacaoPct(par.antes.media_fps, par.depois.media_fps)
  if (v === null) return null
  if (v > LIMIAR_RUIDO_PCT) return 'melhorou'
  if (v < -LIMIAR_RUIDO_PCT) return 'piorou'
  return 'sem_mudanca'
}

export const ROTULO_VEREDICTO_MEDICAO: Record<VeredictoMedicao, string> = {
  melhorou: 'Melhorou',
  sem_mudanca: 'Sem mudança relevante',
  piorou: 'Piorou',
}

export function fps(valor: number): string {
  return Math.round(valor).toString()
}

export function ms(valor: number): string {
  return valor.toFixed(1).replace('.', ',')
}

/** "14/12" a partir de segundos Unix */
export function dataCurta(segundos: number): string {
  const d = new Date(segundos * 1000)
  return `${String(d.getDate()).padStart(2, '0')}/${String(d.getMonth() + 1).padStart(2, '0')}`
}

/** Um jogo só pode ser medido se não tem anticheat (RN25) */
export function podeMedir(jogo: JogoBenchmark): boolean {
  return jogo.bloqueio_anticheat === null
}
