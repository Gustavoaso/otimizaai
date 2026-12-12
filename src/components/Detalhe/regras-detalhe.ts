import type { PontoHistorico } from '../../hooks/useHistorico'

export type Nivel = 'ok' | 'warn' | 'crit'

export interface Limiar {
  warn: number
  crit: number
}

export type ChaveLimiar = 'cpuUso' | 'cpuTemperatura' | 'gpuTemperatura' | 'ramUso' | 'discoUso'
export type Criticos = Record<ChaveLimiar, number>

// Atenção (Warn) é fixo; só o Crítico é editável (RN18). Os números das três tabelas abaixo
// são conferidos contra src-tauri/src/limiares.rs por um teste do Rust: mude os dois juntos.
// Cada tabela termina em linha própria porque o teste lê até a primeira chave que fecha.
export const AVISO_FIXO: Criticos = {
  cpuUso: 75,
  cpuTemperatura: 70,
  gpuTemperatura: 70,
  ramUso: 75,
  discoUso: 80,
}

export const CRITICO_PADRAO: Criticos = {
  cpuUso: 90,
  cpuTemperatura: 85,
  gpuTemperatura: 85,
  ramUso: 90,
  discoUso: 95,
}

export const FAIXAS_CRITICO: Record<ChaveLimiar, [number, number]> = {
  cpuUso: [50, 100],
  cpuTemperatura: [60, 100],
  gpuTemperatura: [60, 100],
  ramUso: [50, 100],
  discoUso: [50, 100],
}

export const ROTULOS_LIMIAR: Record<ChaveLimiar, string> = {
  cpuUso: 'CPU — uso',
  cpuTemperatura: 'CPU — temperatura',
  gpuTemperatura: 'GPU — temperatura',
  ramUso: 'RAM — uso',
  discoUso: 'Disco — uso',
}

export const CHAVES_LIMIAR = Object.keys(AVISO_FIXO) as ChaveLimiar[]

export function unidadeDe(chave: ChaveLimiar): string {
  return chave.endsWith('Temperatura') ? '°C' : '%'
}

export function montarLimiares(criticos: Criticos): Record<ChaveLimiar, Limiar> {
  const limiares = {} as Record<ChaveLimiar, Limiar>
  for (const chave of CHAVES_LIMIAR) limiares[chave] = { warn: AVISO_FIXO[chave], crit: criticos[chave] }
  return limiares
}

// Mensagem de recusa em português (RN14), ou null se o valor vale. Mesmas regras do Rust
export function validarCritico(chave: ChaveLimiar, valor: unknown): string | null {
  const [min, max] = FAIXAS_CRITICO[chave]
  const u = unidadeDe(chave)
  const rotulo = ROTULOS_LIMIAR[chave]
  if (typeof valor !== 'number' || !Number.isInteger(valor)) {
    return `${rotulo}: informe um número inteiro entre ${min}${u} e ${max}${u}.`
  }
  if (valor < min || valor > max) {
    return `${rotulo}: o limite crítico deve ficar entre ${min}${u} e ${max}${u}. Digite um valor dentro dessa faixa.`
  }
  if (valor <= AVISO_FIXO[chave]) {
    const aviso = AVISO_FIXO[chave]
    return `${rotulo}: o limite crítico precisa ser maior que o de atenção (${aviso}${u}). Digite um valor acima de ${aviso}${u}.`
  }
  return null
}

// Padrões, para telas e testes sem o provedor dos limiares
export const LIMIARES = montarLimiares(CRITICO_PADRAO)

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
export function alertaTermico(componente: 'CPU' | 'GPU', temperatura: number | null, limiar: Limiar): string | null {
  if (nivelDe(temperatura, limiar) !== 'crit' || temperatura === null) return null
  return `${componente} em ${temperatura.toFixed(0)}°C — acima do limite configurado de ${limiar.crit}°C`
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
