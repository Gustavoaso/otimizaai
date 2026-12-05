import type { PontoHistorico } from '../../hooks/useHistorico'

export type Nivel = 'ok' | 'warn' | 'crit'

export interface Limiar {
  warn: number
  crit: number
}

// Mesmos valores da tela Configurações (somente leitura na Fase 1) e da RN03 (85 °C)
export const LIMIARES = {
  cpuUso: { warn: 75, crit: 90 },
  temperatura: { warn: 70, crit: 85 },
  ramUso: { warn: 75, crit: 90 },
  discoUso: { warn: 80, crit: 95 },
} as const satisfies Record<string, Limiar>

export const JANELA_SEGUNDOS = 300

// PREMISSA: mais de 15 s sem registro é buraco real (app fechado ou parado) e a linha é interrompida
export const BURACO_SEGUNDOS = 15

export function nivelDe(valor: number | null | undefined, limiar: Limiar): Nivel | null {
  if (typeof valor !== 'number' || !Number.isFinite(valor)) return null
  if (valor >= limiar.crit) return 'crit'
  if (valor >= limiar.warn) return 'warn'
  return 'ok'
}

// Texto da RN03; null quando não há alerta
export function alertaTermico(componente: 'CPU' | 'GPU', temperatura: number | null): string | null {
  if (nivelDe(temperatura, LIMIARES.temperatura) !== 'crit' || temperatura === null) return null
  return `${componente} em ${temperatura.toFixed(0)}°C — acima do limite configurado de ${LIMIARES.temperatura.crit}°C`
}

export function separarTrechos(pontos: PontoHistorico[]): PontoHistorico[][] {
  const trechos: PontoHistorico[][] = []
  let anterior: PontoHistorico | undefined
  for (const ponto of pontos) {
    const atual = trechos[trechos.length - 1]
    if (atual && anterior && ponto.timestamp - anterior.timestamp <= BURACO_SEGUNDOS) atual.push(ponto)
    else trechos.push([ponto])
    anterior = ponto
  }
  return trechos
}

// Topo do eixo para grandezas sem teto fixo (banda): o próximo 1, 2 ou 5 x 10^n
export function topoDaEscala(maximo: number): number {
  if (!Number.isFinite(maximo) || maximo <= 1) return 1
  const base = 10 ** Math.floor(Math.log10(maximo))
  const fator = [1, 2, 5, 10].find((f) => f * base >= maximo) ?? 10
  return fator * base
}

export function formatarTotal(megabytes: number): string {
  return megabytes >= 1024 ? `${(megabytes / 1024).toFixed(1)} GB` : `${megabytes.toFixed(0)} MB`
}
