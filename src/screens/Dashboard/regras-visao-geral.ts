import type { PontoHistorico } from '../../hooks/useHistorico'
import type { HoraHistorico } from '../../hooks/useHistoricoHoras'
import { BURACO_SEGUNDOS } from '../../components/Detalhe/regras-detalhe'

// Regras puras da Visão Geral (mockup R2, docs/mockups/redesign2-r2-2026-12-20.html): janelas do
// gráfico, séries, estatísticas e textos do cabeçalho. Sem React, sem rede.

// A coleta da interface lê o Rust a cada 1 s (RN01); o texto do cabeçalho vem daqui
export const INTERVALO_COLETA_S = 1

export interface JanelaGrafico {
  id: '1min' | '5min' | '1h' | '24h'
  rotulo: string
  segundos: number
  /** Legenda da linha tracejada; null = o histórico (24 h, RN02) não guarda o período anterior */
  anterior: string | null
  /** Marcas do eixo x, da mais antiga até "agora" */
  marcas: string[]
  /** Releitura do banco; a janela curta acompanha a coleta */
  releituraMs: number
}

export const JANELA_1_MIN: JanelaGrafico = { id: '1min', rotulo: '1 min', segundos: 60, anterior: '1 min antes', marcas: ['-1:00', '-0:48', '-0:36', '-0:24', '-0:12', 'agora'], releituraMs: 1000 }

export const JANELA_5_MIN: JanelaGrafico = { id: '5min', rotulo: '5 min', segundos: 300, anterior: '5 min antes', marcas: ['-5:00', '-4:00', '-3:00', '-2:00', '-1:00', 'agora'], releituraMs: 5000 }

export const JANELA_1_H: JanelaGrafico = { id: '1h', rotulo: '1 h', segundos: 3600, anterior: '1 h antes', marcas: ['-60 min', '-50', '-40', '-30', '-20', '-10', 'agora'], releituraMs: 15000 }

export const JANELA_24_H: JanelaGrafico = { id: '24h', rotulo: '24 h', segundos: 86400, anterior: null, marcas: ['-24 h', '-20 h', '-16 h', '-12 h', '-8 h', '-4 h', 'agora'], releituraMs: 60000 }

export const JANELAS: JanelaGrafico[] = [JANELA_1_MIN, JANELA_5_MIN, JANELA_1_H, JANELA_24_H]

// A janela inicial é a de 5 min, como no mockup
export const JANELA_INICIAL = JANELAS.indexOf(JANELA_5_MIN)

export type Ponto = readonly [x: number, y: number]

export const LARGURA_GRAFICO = 100
export const ALTURA_GRAFICO = 50

/** "Atualizado há 1 s" / "há 2 min"; sem leitura não há horário a mostrar */
export function textoAtualizado(ultima: Date | null, agora: Date): string {
  if (!ultima) return 'Sem leitura'
  const s = Math.max(0, Math.floor((agora.getTime() - ultima.getTime()) / 1000))
  if (s < 60) return `Atualizado há ${s} s`
  return `Atualizado há ${Math.floor(s / 60)} min`
}

/** Pontos da série em x (0 a 100) dentro da janela que termina em `fim`; fora dela não entram */
export function pontosNaJanela(pontos: PontoHistorico[], fim: number, janela: number, deslocamento = 0): PontoHistorico[] {
  const inicio = fim - janela
  return pontos
    .filter((p) => p.timestamp > inicio - deslocamento && p.timestamp <= fim - deslocamento)
    .map((p) => ({ timestamp: p.timestamp + deslocamento, valor: p.valor }))
}

/** Trechos contínuos: buraco de mais de 15 s no banco interrompe a linha (como nos detalhes) */
export function trechosDe(pontos: PontoHistorico[], buraco = BURACO_SEGUNDOS): PontoHistorico[][] {
  const trechos: PontoHistorico[][] = []
  let anterior: PontoHistorico | undefined
  for (const p of pontos) {
    const atual = trechos[trechos.length - 1]
    if (atual && anterior && p.timestamp - anterior.timestamp <= buraco) atual.push(p)
    else trechos.push([p])
    anterior = p
  }
  return trechos
}

/** 24 h: cada hora vira um ponto (média); hora que falta interrompe a linha */
export function pontosDasHoras(horas: HoraHistorico[]): PontoHistorico[] {
  return horas.map((h) => ({ timestamp: h.hora, valor: h.media }))
}

export function paraCoordenadas(trecho: PontoHistorico[], fim: number, janela: number, topo: number): Ponto[] {
  const inicio = fim - janela
  return trecho.map((p) => {
    const x = Math.min(1, Math.max(0, (p.timestamp - inicio) / janela)) * LARGURA_GRAFICO
    const y = ALTURA_GRAFICO * (1 - Math.min(1, Math.max(0, p.valor / topo)))
    return [x, y] as const
  })
}

const f = (n: number) => n.toFixed(2)

export function caminhoLinha(trechos: Ponto[][]): string {
  return trechos
    .filter((t) => t.length > 0)
    .map((t) => t.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${f(x)},${f(y)}`).join(' '))
    .join(' ')
}

export function caminhoArea(trechos: Ponto[][]): string {
  return trechos
    .filter((t) => t.length > 1)
    .map((t) => {
      const primeiro = t[0]
      const ultimo = t[t.length - 1]
      if (!primeiro || !ultimo) return ''
      return `${t.map(([x, y], i) => `${i === 0 ? 'M' : 'L'}${f(x)},${f(y)}`).join(' ')} L${f(ultimo[0])},${ALTURA_GRAFICO} L${f(primeiro[0])},${ALTURA_GRAFICO} Z`
    })
    .join(' ')
}

export interface Estatisticas {
  media: number
  pico: number
  minimo: number | null
  /** Unix (s) do maior valor; na janela de 24 h é o início da hora do pico */
  picoEm: number
}

/** Janelas até 1 h: pontos do banco (1 por segundo) */
export function estatisticasDe(pontos: PontoHistorico[]): Estatisticas | null {
  const validos = pontos.filter((p) => Number.isFinite(p.valor))
  if (validos.length === 0) return null
  let soma = 0
  let maior = validos[0] as PontoHistorico
  let menor = validos[0] as PontoHistorico
  for (const p of validos) {
    soma += p.valor
    if (p.valor > maior.valor) maior = p
    if (p.valor < menor.valor) menor = p
  }
  return { media: soma / validos.length, pico: maior.valor, minimo: menor.valor, picoEm: maior.timestamp }
}

/** 24 h: o banco resume por hora (média, mínimo, máximo, amostras, D-091); o mínimo é o menor das horas com amostra */
export function estatisticasDasHoras(horas: HoraHistorico[]): Estatisticas | null {
  const com = horas.filter((h) => h.amostras > 0)
  if (com.length === 0) return null
  const amostras = com.reduce((s, h) => s + h.amostras, 0)
  const media = com.reduce((s, h) => s + h.media * h.amostras, 0) / amostras
  const maior = com.reduce((m, h) => (h.maximo > m.maximo ? h : m), com[0] as HoraHistorico)
  const minimo = Math.min(...com.map((h) => h.minimo))
  return { media, pico: maior.maximo, minimo, picoEm: maior.hora }
}

export function horaDoPico(unix: number, janela24h: boolean): string {
  const data = new Date(unix * 1000)
  if (janela24h) return `${String(data.getHours()).padStart(2, '0')}h`
  return data.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', hour12: false })
}

/** Número com vírgula decimal, como no mockup ("3,9", "0,0") */
export function numero(valor: number, casas: number): string {
  return valor.toLocaleString('pt-BR', { minimumFractionDigits: casas, maximumFractionDigits: casas })
}

/** Rótulos do eixo y: topo, 3/4, 1/2, 1/4 e 0; percentual leva "%" só no topo (mockup) */
export function rotulosEixoY(topo: number, unidade: '%' | 'Mbps'): string[] {
  const casas = Number.isInteger(topo) && topo >= 4 ? 0 : 2
  const n = (v: number) => numero(v, Number.isInteger(v) ? 0 : casas)
  const valores = [topo, topo * 0.75, topo / 2, topo / 4, 0].map(n)
  return valores.map((v, i) => (i === 0 ? `${v}${unidade === '%' ? '%' : ' Mbps'}` : v))
}

// Nota do Health Score: mesmos cortes do health.rs (RN04): 80 ou mais é bom, 50 ou mais atenção
export type NivelNota = 'ok' | 'warn' | 'crit'
export function nivelDaNota(nota: number): NivelNota {
  return nota >= 80 ? 'ok' : nota >= 50 ? 'warn' : 'crit'
}

/** PREMISSA: thread ativa = núcleo lógico com pelo menos 1% de uso na leitura atual */
export function threadsAtivas(usoPorNucleo: number[]): number {
  return usoPorNucleo.filter((u) => Number.isFinite(u) && u >= 1).length
}

export function gigahertz(mhz: number): string {
  return `${numero(mhz / 1000, 1)} GHz`
}

export function gigabytes(mb: number): string {
  return numero(mb / 1024, 1)
}

export interface DadosGrafico {
  atual: Ponto[][]
  anterior: Ponto[][]
  /** Ponta da linha "agora", em coordenadas do desenho */
  ponta: Ponto | null
  topo: number
  /** Menos de 2 pontos: não há linha a desenhar */
  semLinha: boolean
}

/**
 * Junta o período atual e o anterior (já deslocado para cima do atual) no mesmo desenho.
 * `topo` é 100 para percentuais; sem teto fixo (rede) a escala acompanha o maior valor das duas linhas.
 */
export function montarDados(
  atuais: PontoHistorico[],
  anteriores: PontoHistorico[],
  fim: number,
  janela: number,
  topoFixo: number | null,
  buraco: number,
  escala: (maximo: number) => number,
): DadosGrafico {
  const maior = [...atuais, ...anteriores].reduce((m, p) => (Number.isFinite(p.valor) ? Math.max(m, p.valor) : m), 0)
  const topo = topoFixo ?? escala(maior)
  const converter = (pontos: PontoHistorico[]) => trechosDe(pontos, buraco).map((t) => paraCoordenadas(t, fim, janela, topo))
  const atual = converter(atuais)
  const anterior = converter(anteriores)
  const ultimoTrecho = atual[atual.length - 1]
  return {
    atual,
    anterior,
    ponta: ultimoTrecho?.[ultimoTrecho.length - 1] ?? null,
    topo,
    semLinha: atuais.length < 2,
  }
}
