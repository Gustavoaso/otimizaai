import { useEffect, useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useMetricas } from './metricas'
import { useLimiares } from './limiares'
import { consultarHistorico, type PontoHistorico } from './useHistorico'
import { analisar, type ConsumidorRam, type EntradaDiagnostico, type ResultadoDiagnostico, type SeriesDiagnostico } from './diagnostico'
import { JANELA_24H_SEGUNDOS, MAX_CONSUMIDORES, REANALISE_MS } from './diagnostico-limiares'
import type { HorasDiagnostico } from './diagnostico-tendencias'
import { consultarHistoricoHoras } from './useHistoricoHoras'
import type { ListaRam } from './otimizacoes'

export type Diagnostico =
  | { estado: 'carregando' }
  | { estado: 'indisponivel' }
  | { estado: 'pronto'; resultado: ResultadoDiagnostico; analisadoEm: Date; horas: HorasDiagnostico | null }

const TIPOS: Record<keyof SeriesDiagnostico, string> = {
  cpuUso: 'cpu_uso',
  cpuTemp: 'cpu_temp',
  gpuUso: 'gpu_uso',
  gpuTemp: 'gpu_temp',
  ramUso: 'ram_uso',
}

const SERIES_VAZIAS: SeriesDiagnostico = { cpuUso: [], cpuTemp: [], gpuUso: [], gpuTemp: [], ramUso: [] }

async function lerSeries(janelaSegundos: number): Promise<SeriesDiagnostico> {
  // A janela de 24 h analisa pelas horas agregadas: não traz ~86 mil linhas por tipo
  if (janelaSegundos === JANELA_24H_SEGUNDOS) return SERIES_VAZIAS
  const chaves = Object.keys(TIPOS) as (keyof SeriesDiagnostico)[]
  const listas = await Promise.all(chaves.map((chave) => consultarHistorico(TIPOS[chave], janelaSegundos)))
  return Object.fromEntries(chaves.map((chave, i) => [chave, listas[i]])) as unknown as SeriesDiagnostico
}

// Só os dois tipos que a análise e os gráficos usam, um depois do outro: o banco é lido por uma
// consulta de cada vez. Falha vira null (a tela distingue "indisponível" de "sem histórico").
// Sem resposta em TIMEOUT_HORAS_MS também vira null: a tela não fica "carregando" para sempre.
export const TIMEOUT_HORAS_MS = 10_000

async function lerHoras(): Promise<HorasDiagnostico | null> {
  let timer: ReturnType<typeof setTimeout> | undefined
  // Depois do timeout a 2ª consulta não começa: consultas atrasadas não se acumulam a cada minuto
  let expirou = false
  const limite = new Promise<null>((resolve) => {
    timer = setTimeout(() => {
      expirou = true
      resolve(null)
    }, TIMEOUT_HORAS_MS)
  })
  const leitura = (async () => {
    try {
      const cpuUso = await consultarHistoricoHoras('cpu_uso')
      if (expirou) return null
      const ramUso = await consultarHistoricoHoras('ram_uso')
      return Array.isArray(cpuUso) && Array.isArray(ramUso) ? { cpuUso, ramUso } : null
    } catch {
      return null
    }
  })()
  try {
    return await Promise.race([leitura, limite])
  } finally {
    clearTimeout(timer)
  }
}

// Mesma lista da tela Liberar RAM, por command só de leitura (D-072); falha vira lista vazia
async function lerConsumidores(): Promise<ConsumidorRam[]> {
  try {
    const lista = await invoke<ListaRam>('get_consumidores_ram')
    return [...lista.grupos]
      .sort((a, b) => b.bytes - a.bytes)
      .slice(0, MAX_CONSUMIDORES)
      .map((g) => ({ nome: g.nome_exibicao, bytes: g.bytes }))
  } catch {
    return []
  }
}

/**
 * Diagnóstico (RN28): relê o histórico da janela a cada minuto (get_historico, sem command novo),
 * junta com a leitura atual (swap, disco, coleta) e aplica as regras puras de `diagnostico.ts`.
 */
export function useDiagnostico(janelaSegundos: number): Diagnostico {
  const { cpu, ram, disco } = useMetricas()
  const { limiares } = useLimiares()
  // swap e disco são fotografados no tick de 60 s: a análise não roda a cada segundo (RN11)
  const [leitura, setLeitura] = useState<{
    janela: number
    series: SeriesDiagnostico | null
    horas: HorasDiagnostico | null
    swap: EntradaDiagnostico['swap']
    disco: EntradaDiagnostico['disco']
    em: Date
  } | null>(null)
  const [consumidores, setConsumidores] = useState<ConsumidorRam[]>([])

  const coletaParada = cpu.erro || ram.erro || disco.erro
  const respondeu = cpu.metrica !== null && ram.metrica !== null && disco.carregado

  // Valores ao vivo lidos só no momento do tick, sem entrar nas dependências
  const aoVivo = useRef({ swap: null as EntradaDiagnostico['swap'], disco: null as EntradaDiagnostico['disco'] })
  useEffect(() => {
    aoVivo.current = {
      swap: ram.metrica
        ? { uso_pct: ram.metrica.swap_uso_pct, total_mb: ram.metrica.swap_total_mb, usada_mb: ram.metrica.swap_usada_mb }
        : null,
      disco: disco.principal
        ? { nome: disco.principal.nome, uso_pct: disco.principal.uso_pct, usado_gb: disco.principal.usado_gb, total_gb: disco.principal.total_gb }
        : null,
    }
  })

  const entrada = useMemo(
    () =>
      leitura?.series && leitura.janela === janelaSegundos
        ? {
            janelaSegundos,
            series: leitura.series,
            swap: leitura.swap,
            disco: leitura.disco,
            coletaParada,
            limiares,
            consumidoresRam: consumidores,
            horas: leitura.horas,
          }
        : null,
    [leitura, janelaSegundos, coletaParada, limiares, consumidores],
  )
  const resultado = useMemo(() => (entrada ? analisar(entrada) : null), [entrada])
  const resultadoParada = useMemo(() => (coletaParada ? analisar(entradaParada(limiares, janelaSegundos)) : null), [coletaParada, limiares, janelaSegundos])
  const temAchadoRam = resultado?.achados.some((a) => a.id === 'ram' || a.id === 'ram-subindo') ?? false

  useEffect(() => {
    let ativo = true
    // Uma leitura por vez: se a anterior ainda não terminou, o tick espera o próximo
    let lendo = false
    const ler = async () => {
      if (lendo) return
      lendo = true
      try {
        let series: SeriesDiagnostico | null = null
        try {
          series = await lerSeries(janelaSegundos)
        } catch {
          series = null
        }
        const horas = await lerHoras()
        if (ativo) setLeitura({ janela: janelaSegundos, series, horas, ...aoVivo.current, em: new Date() })
      } finally {
        lendo = false
      }
    }
    void ler()
    const timer = setInterval(ler, REANALISE_MS)
    return () => {
      ativo = false
      clearInterval(timer)
    }
  }, [janelaSegundos, respondeu])

  // Os maiores consumidores só são pedidos quando há achado de RAM, e acompanham a reanálise
  const lidoEm = leitura?.em
  useEffect(() => {
    if (!temAchadoRam) return
    let ativo = true
    void lerConsumidores().then((lista) => ativo && setConsumidores(lista))
    return () => {
      ativo = false
    }
  }, [temAchadoRam, lidoEm])

  if (!respondeu && !coletaParada) return { estado: 'carregando' }
  if (coletaParada && resultadoParada) return { estado: 'pronto', resultado: resultadoParada, analisadoEm: leitura?.em ?? new Date(), horas: null }
  if (!leitura || leitura.janela !== janelaSegundos) return { estado: 'carregando' }
  if (!resultado || !leitura.series) return { estado: 'indisponivel' }
  // Na janela de 24 h, sem as horas não há o que analisar
  if (janelaSegundos === JANELA_24H_SEGUNDOS && !leitura.horas) return { estado: 'indisponivel' }
  return { estado: 'pronto', resultado, analisadoEm: leitura.em, horas: leitura.horas }
}

// Coleta parada pausa os demais achados: não usa séries nem leitura atual
function entradaParada(limiares: ReturnType<typeof useLimiares>['limiares'], janelaSegundos: number) {
  const vazia: PontoHistorico[] = []
  return {
    janelaSegundos,
    series: { cpuUso: vazia, cpuTemp: vazia, gpuUso: vazia, gpuTemp: vazia, ramUso: vazia },
    swap: null,
    disco: null,
    coletaParada: true,
    limiares,
    consumidoresRam: [],
  }
}
