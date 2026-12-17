import { BURACO_SEGUNDOS, type ChaveLimiar, type Limiar } from '../components/Detalhe/regras-detalhe'
import type { PontoHistorico } from './useHistorico'
import { formatarMemoria } from './otimizacoes'
import {
  COBERTURA_MINIMA,
  CPU_ALTA_PCT,
  DISCO_CHEIO_PCT,
  MAX_CONSUMIDORES,
  HORAS_COMPLETAS_MINIMAS,
  JANELA_24H_SEGUNDOS,
  RAM_ALTA_PCT,
  SWAP_ALTA_PCT,
} from './diagnostico-limiares'
import { achadoPicoCpu, achadoRamSubindo, contarHorasCompletas, type HorasDiagnostico } from './diagnostico-tendencias'

// Regras do diagnóstico (RN28): funções puras sobre o que o app já coleta. Sem React, sem rede.

export type Gravidade = 'critico' | 'atencao' | 'info'

export interface Recomendacao {
  /** id de tela já existente (a navegação do App) */
  tela: string
  rotulo: string
}

export interface ConsumidorRam {
  nome: string
  bytes: number
}

export interface Achado {
  id: string
  gravidade: Gravidade
  titulo: string
  evidencia: string[]
  /** Sempre uma hipótese: a tela marca como tal */
  causa: string
  observacao?: string
  /** Só no achado de RAM; vazio = não foi possível ler os processos */
  consumidores?: ConsumidorRam[]
  recomendacao: Recomendacao | null
}

export interface SeriesDiagnostico {
  cpuUso: PontoHistorico[]
  cpuTemp: PontoHistorico[]
  gpuUso: PontoHistorico[]
  gpuTemp: PontoHistorico[]
  ramUso: PontoHistorico[]
}

export interface EntradaDiagnostico {
  janelaSegundos: number
  series: SeriesDiagnostico
  /** Leitura atual da swap; null sem leitura */
  swap: { uso_pct: number; total_mb: number; usada_mb: number } | null
  /** Maior volume, como a RN18 */
  disco: { nome: string; uso_pct: number; usado_gb: number; total_gb: number } | null
  coletaParada: boolean
  limiares: Record<ChaveLimiar, Limiar>
  consumidoresRam: ConsumidorRam[]
  /** Horas agregadas de CPU e RAM; só a janela de 24 h analisa por elas (RN28.9) */
  horas?: HorasDiagnostico | null
  /** Instante da análise em segundos (só a janela de 24 h usa); padrão: o relógio do sistema */
  agora?: number
}

export interface ResultadoDiagnostico {
  achados: Achado[]
  coletaParada: boolean
  /** Janela sem amostras suficientes: quanto há e quanto precisa (segundos) */
  insuficiente: {
    cobertoSegundos: number
    necessarioSegundos: number
    /** Só na janela de 24 h, que conta horas completas em vez de segundos */
    horas?: { completas: number; necessarias: number }
  } | null
  /** Maiores valores da janela, para o estado "tudo certo" */
  maiores: string[]
}

const ORDEM: Record<Gravidade, number> = { critico: 0, atencao: 1, info: 2 }

export const ROTULO_GRAVIDADE: Record<Gravidade, string> = { critico: 'Crítico', atencao: 'Atenção', info: 'Info' }

export function textoJanela(segundos: number): string {
  return segundos > 3600 ? `${Math.round(segundos / 3600)} h` : `${Math.round(segundos / 60)} min`
}

/** Tempo realmente coberto por amostras: buracos de mais de BURACO_SEGUNDOS não contam */
export function segundosCobertos(pontos: PontoHistorico[]): number {
  const ordenados = [...pontos].sort((a, b) => a.timestamp - b.timestamp)
  let total = 0
  ordenados.forEach((ponto, i) => {
    const anterior = ordenados[i - 1]
    const passo = anterior ? ponto.timestamp - anterior.timestamp : 0
    if (passo > 0 && passo <= BURACO_SEGUNDOS) total += passo
  })
  return total
}

function valores(pontos: PontoHistorico[]): number[] {
  return pontos.map((p) => p.valor).filter((v) => Number.isFinite(v))
}

function media(pontos: PontoHistorico[]): number | null {
  const v = valores(pontos)
  return v.length === 0 ? null : v.reduce((soma, x) => soma + x, 0) / v.length
}

function maximo(pontos: PontoHistorico[]): number | null {
  const v = valores(pontos)
  return v.length === 0 ? null : Math.max(...v)
}

// D-072: o gatilho é o menor entre o valor fixo e o limite Crítico configurado (RN18). O Atenção da
// RN18 é fixo (RAM 75, disco 80) e não entra: baixaria o gatilho padrão sem o dono ter configurado nada
const gatilho = (fixo: number, l: Limiar) => Math.min(fixo, l.crit)

const pct = (n: number) => `${n.toFixed(0)}%`
const graus = (n: number) => `${n.toFixed(0)} °C`

function bom(pontos: PontoHistorico[], janelaSegundos: number): boolean {
  return segundosCobertos(pontos) >= janelaSegundos * COBERTURA_MINIMA
}

function achadoRam(e: EntradaDiagnostico, mediaRam: number | null, janela: string): Achado | null {
  const ramAlta = mediaRam !== null && mediaRam > gatilho(RAM_ALTA_PCT, e.limiares.ramUso)
  const swapAlta = e.swap !== null && e.swap.total_mb > 0 && e.swap.uso_pct > SWAP_ALTA_PCT
  if (!ramAlta && !swapAlta) return null

  const critico = (mediaRam !== null && mediaRam >= e.limiares.ramUso.crit) || (ramAlta && swapAlta)
  const evidencia: string[] = []
  if (mediaRam !== null) {
    evidencia.push(`Uso médio de RAM: ${pct(mediaRam)} nos últimos ${janela} (máximo ${pct(maximo(e.series.ramUso) ?? mediaRam)})`)
  }
  if (e.swap && e.swap.total_mb > 0) {
    evidencia.push(`Swap em uso agora: ${pct(e.swap.uso_pct)} (${formatarMemoria(e.swap.usada_mb * 1_000_000)})`)
  }
  evidencia.push(`Limite Crítico de RAM configurado: ${pct(e.limiares.ramUso.crit)}`)

  return {
    id: 'ram',
    gravidade: critico ? 'critico' : 'atencao',
    titulo: 'RAM pressionada',
    evidencia,
    causa: swapAlta
      ? 'Programas abertos podem estar somando mais memória do que o computador tem de sobra, e o sistema passou a usar o disco como memória (swap), que é bem mais lento.'
      : 'Programas abertos podem estar somando quase toda a memória disponível; com pouca folga, o sistema tende a ficar mais lento.',
    consumidores: e.consumidoresRam.slice(0, MAX_CONSUMIDORES),
    recomendacao: { tela: 'liberar-ram', rotulo: 'Abrir Liberar RAM' },
  }
}

function achadoCpu(e: EntradaDiagnostico, mediaCpu: number | null, janela: string): Achado | null {
  if (mediaCpu === null || mediaCpu <= gatilho(CPU_ALTA_PCT, e.limiares.cpuUso)) return null
  return {
    id: 'cpu',
    gravidade: mediaCpu >= e.limiares.cpuUso.crit ? 'critico' : 'atencao',
    titulo: 'CPU alta de forma sustentada',
    evidencia: [
      `Uso médio da CPU: ${pct(mediaCpu)} nos últimos ${janela} (máximo ${pct(maximo(e.series.cpuUso) ?? mediaCpu)})`,
      `Limite Crítico de CPU configurado: ${pct(e.limiares.cpuUso.crit)}`,
    ],
    causa: 'Algum programa (ou vários) pode estar trabalhando sem parar, por exemplo uma atualização, uma indexação ou um programa travado em segundo plano.',
    observacao:
      'O OtimizaAí ainda não mede o uso de CPU por programa, então não consegue dizer qual é o responsável. Use o gerenciador de tarefas do sistema para ver quem consome.',
    recomendacao: { tela: 'cpu', rotulo: 'Ver detalhes da CPU' },
  }
}

function achadoTemperatura(
  e: EntradaDiagnostico,
  componente: 'CPU' | 'GPU',
  temp: PontoHistorico[],
  carga: PontoHistorico[],
  janela: string,
  limiteCarga: number,
): Achado | null {
  const chave = componente === 'CPU' ? 'cpuTemperatura' : 'gpuTemperatura'
  const mediaTemp = media(temp)
  if (mediaTemp === null || !bom(temp, e.janelaSegundos) || mediaTemp < e.limiares[chave].warn) return null

  const mediaCarga = media(carga)
  const comCarga = mediaCarga !== null && mediaCarga > limiteCarga
  const evidencia = [
    `Temperatura média da ${componente}: ${graus(mediaTemp)} nos últimos ${janela} (máximo ${graus(maximo(temp) ?? mediaTemp)})`,
    mediaCarga === null ? `Uso da ${componente} no período: sem leitura` : `Uso médio da ${componente} no período: ${pct(mediaCarga)}`,
    `Limite de Atenção: ${graus(e.limiares[chave].warn)}; limite Crítico configurado: ${graus(e.limiares[chave].crit)}`,
  ]
  return {
    id: componente === 'CPU' ? 'temp-cpu' : 'temp-gpu',
    gravidade: mediaTemp >= e.limiares[chave].crit ? 'critico' : 'atencao',
    titulo: `${componente} quente`,
    evidencia,
    causa: comCarga
      ? 'O calor pode ser consequência da carga alta e contínua; se a temperatura continua subindo, a refrigeração pode estar no limite.'
      : 'O calor sem carga alta pode indicar ventilação obstruída, poeira, pasta térmica ressecada ou ambiente quente.',
    recomendacao: { tela: componente === 'CPU' ? 'cpu' : 'gpu', rotulo: `Ver detalhes da ${componente}` },
  }
}

function achadoDisco(e: EntradaDiagnostico): Achado | null {
  if (!e.disco || e.disco.uso_pct <= gatilho(DISCO_CHEIO_PCT, e.limiares.discoUso)) return null
  return {
    id: 'disco',
    gravidade: e.disco.uso_pct >= e.limiares.discoUso.crit ? 'critico' : 'atencao',
    titulo: 'Disco quase cheio',
    evidencia: [
      `Volume ${e.disco.nome}: ${pct(e.disco.uso_pct)} usado (${e.disco.usado_gb.toFixed(0)} GB de ${e.disco.total_gb.toFixed(0)} GB)`,
      `Limite Crítico de disco configurado: ${pct(e.limiares.discoUso.crit)}`,
    ],
    causa: 'Arquivos temporários, caches, downloads antigos ou jogos e programas grandes podem estar ocupando o espaço; disco muito cheio deixa o sistema e as atualizações mais lentos.',
    recomendacao: { tela: 'limpeza', rotulo: 'Abrir Limpeza de disco' },
  }
}

function achadoColetaParada(): Achado {
  return {
    id: 'coleta-parada',
    gravidade: 'critico',
    titulo: 'Coleta parada',
    evidencia: ['Sem amostras novas há mais de 5 s (RN15). Os demais achados ficam pausados.'],
    causa: 'A coleta pode ter travado ou falhado por um erro interno; o app tenta recomeçar sozinho após 5 s.',
    observacao: 'Se a coleta não voltar em alguns segundos, feche e abra o OtimizaAí.',
    recomendacao: null,
  }
}

function achadoSemSensor(): Achado {
  return {
    id: 'sem-sensor-temperatura',
    gravidade: 'info',
    titulo: 'Temperatura indisponível',
    evidencia: ['Nenhuma leitura de temperatura de CPU ou GPU na janela.'],
    causa: 'O sistema ou o driver pode não entregar o sensor de temperatura a aplicativos (varia por equipamento).',
    observacao: 'Sem a temperatura, o diagnóstico não consegue avisar de superaquecimento.',
    recomendacao: null,
  }
}

function resumoMaiores(e: EntradaDiagnostico): string[] {
  const itens: string[] = []
  const cpu = maximo(e.series.cpuUso)
  const ram = maximo(e.series.ramUso)
  const tempCpu = maximo(e.series.cpuTemp)
  const tempGpu = maximo(e.series.gpuTemp)
  if (cpu !== null) itens.push(`CPU ${pct(cpu)}`)
  if (ram !== null) itens.push(`RAM ${pct(ram)}`)
  if (e.disco) itens.push(`disco ${pct(e.disco.uso_pct)}`)
  if (tempCpu !== null) itens.push(`CPU a ${graus(tempCpu)}`)
  if (tempGpu !== null) itens.push(`GPU a ${graus(tempGpu)}`)
  return itens
}

function maiorHora(horas: { maximo: number }[]): number | null {
  return horas.length === 0 ? null : Math.max(...horas.map((h) => h.maximo))
}

// Janela de 24 h (RN28.9): tendências por hora, só com horas completas
function analisar24h(e: EntradaDiagnostico): ResultadoDiagnostico {
  const horas = e.horas ?? { cpuUso: [], ramUso: [] }
  const completas = contarHorasCompletas(horas, e.agora)
  const completa = completas >= HORAS_COMPLETAS_MINIMAS

  const ramSubindo = completa ? achadoRamSubindo(horas.ramUso, e.limiares.ramUso.crit, e.agora) : null
  if (ramSubindo) ramSubindo.consumidores = e.consumidoresRam.slice(0, MAX_CONSUMIDORES)
  const lista = [achadoDisco(e), completa ? achadoPicoCpu(horas.cpuUso, e.agora) : null, ramSubindo]
    .filter((a): a is Achado => a !== null)
    .sort((a, b) => ORDEM[a.gravidade] - ORDEM[b.gravidade])

  const cpu = maiorHora(horas.cpuUso.filter((h) => !h.incompleta))
  const ram = maiorHora(horas.ramUso.filter((h) => !h.incompleta))
  const maiores: string[] = []
  if (cpu !== null) maiores.push(`CPU ${pct(cpu)}`)
  if (ram !== null) maiores.push(`RAM ${pct(ram)}`)
  if (e.disco) maiores.push(`disco ${pct(e.disco.uso_pct)}`)

  return {
    achados: lista,
    coletaParada: false,
    insuficiente: completa
      ? null
      : {
          cobertoSegundos: completas * 3600,
          necessarioSegundos: HORAS_COMPLETAS_MINIMAS * 3600,
          horas: { completas, necessarias: HORAS_COMPLETAS_MINIMAS },
        },
    maiores,
  }
}

export function analisar(e: EntradaDiagnostico): ResultadoDiagnostico {
  // Sem amostras novas, qualquer conclusão seria sobre dado velho (RN28.5)
  if (e.coletaParada) {
    return { achados: [achadoColetaParada()], coletaParada: true, insuficiente: null, maiores: [] }
  }
  if (e.janelaSegundos === JANELA_24H_SEGUNDOS) return analisar24h(e)

  const janela = textoJanela(e.janelaSegundos)
  const necessario = e.janelaSegundos * COBERTURA_MINIMA
  const coberto = Math.min(segundosCobertos(e.series.cpuUso), segundosCobertos(e.series.ramUso))
  const janelaCompleta = coberto >= necessario

  const achados: (Achado | null)[] = [achadoDisco(e)]
  if (janelaCompleta) {
    achados.push(
      achadoRam(e, media(e.series.ramUso), janela),
      achadoCpu(e, media(e.series.cpuUso), janela),
      achadoTemperatura(e, 'CPU', e.series.cpuTemp, e.series.cpuUso, janela, gatilho(CPU_ALTA_PCT, e.limiares.cpuUso)),
      achadoTemperatura(e, 'GPU', e.series.gpuTemp, e.series.gpuUso, janela, CPU_ALTA_PCT),
    )
    if (e.series.cpuTemp.length === 0 && e.series.gpuTemp.length === 0) achados.push(achadoSemSensor())
  }

  const lista = achados
    .filter((a): a is Achado => a !== null)
    .sort((a, b) => ORDEM[a.gravidade] - ORDEM[b.gravidade])

  return {
    achados: lista,
    coletaParada: false,
    insuficiente: janelaCompleta ? null : { cobertoSegundos: Math.round(coberto), necessarioSegundos: Math.round(necessario) },
    maiores: resumoMaiores(e),
  }
}

export function contarPorGravidade(achados: Achado[]): Record<Gravidade, number> {
  const total: Record<Gravidade, number> = { critico: 0, atencao: 0, info: 0 }
  for (const a of achados) total[a.gravidade] += 1
  return total
}

/** "6 min", "45 s"; a partir de 60 s arredonda para o minuto mais próximo (90 s = "2 min") */
export function textoDuracao(segundos: number): string {
  return segundos >= 60 ? `${Math.round(segundos / 60)} min` : `${Math.round(segundos)} s`
}
