// Tipos e regras puras do "Vai rodar?" (RN26). Os nomes espelham o que o Rust devolve
// (src-tauri/src/jogos/tipos.rs): snake_case, e os valores dos enums em snake_case.

export type Veredito = 'roda' | 'roda_com_ajustes' | 'provavelmente_nao_roda' | 'nao_sei_avaliar'

export type ResultadoCriterio = 'atende_recomendado' | 'so_minimo' | 'abaixo_minimo' | 'nao_sei_avaliar' | 'nao_lido'

export interface JogoResumo {
  id: string
  nome: string
  steam_app_id: number | null
  genero: string
  ano: number
}

export interface ResultadoBusca {
  jogos: JogoResumo[]
  parecidos: JogoResumo[]
}

export interface PlacaCatalogo {
  id: string
  nome: string
  fabricante: string
  nivel: number
  vram_gb: number
}

export interface Criterio {
  id: 'cpu' | 'gpu' | 'vram' | 'ram' | 'disco' | 'so'
  rotulo: string
  seu_pc: string | null
  detalhe: string | null
  minimo: string
  recomendado: string
  resultado: ResultadoCriterio
}

export interface FaixaFps {
  min: number
  max: number
  contexto: string
  confianca: string
}

export interface MedicaoPropria {
  media_fps: number
  /** Erro da faixa estimada em %; `null` se o jogo não é da lista curada */
  erro_pct: number | null
}

export interface Avaliacao {
  jogo: JogoResumo
  veredito: Veredito
  resumo: string
  criterios: Criterio[]
  faixa_fps: FaixaFps | null
  placa_informada: boolean
  erro_leitura: string | null
  erro_detalhe: string | null
  ajustes: string | null
  medicao_propria: MedicaoPropria | null
  o_que_mudaria: string | null
  versao_catalogo: string
}

// D-050: capa da CDN pública do Steam, pedida só pelo código do jogo
const CDN_STEAM = 'https://cdn.cloudflare.steamstatic.com/steam/apps'

/** Endereço da capa; `null` sem código do jogo (a tela mostra a letra inicial) */
export function urlCapa(steamAppId: number | null): string | null {
  return steamAppId != null && Number.isInteger(steamAppId) && steamAppId > 0 ? `${CDN_STEAM}/${steamAppId}/header.jpg` : null
}

export function letraInicial(nome: string): string {
  return nome.trim().charAt(0).toUpperCase() || '?'
}

export const ROTULO_VEREDITO: Record<Veredito, string> = {
  roda: 'Roda',
  roda_com_ajustes: 'Roda com ajustes',
  provavelmente_nao_roda: 'Provavelmente não roda',
  nao_sei_avaliar: 'Sem veredito',
}

export const ROTULO_RESULTADO: Record<ResultadoCriterio, string> = {
  atende_recomendado: 'Atende o recomendado',
  so_minimo: 'Só o mínimo',
  abaixo_minimo: 'Abaixo do mínimo',
  nao_sei_avaliar: 'Não sei avaliar',
  nao_lido: 'Não lido',
}

/** A GPU precisa de ajuda do usuário: não há veredito por falta dela, e ela não foi informada */
export function precisaEscolherPlaca(a: Avaliacao): boolean {
  if (a.placa_informada || a.erro_leitura) return false
  return a.criterios.some(c => c.id === 'gpu' && c.resultado === 'nao_sei_avaliar')
}
