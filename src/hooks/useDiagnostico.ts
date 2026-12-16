import { useEffect, useMemo, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useMetricas } from './metricas'
import { useLimiares } from './limiares'
import { consultarHistorico, type PontoHistorico } from './useHistorico'
import { analisar, type ConsumidorRam, type ResultadoDiagnostico, type SeriesDiagnostico } from './diagnostico'
import { MAX_CONSUMIDORES, REANALISE_MS } from './diagnostico-limiares'
import type { ListaRam } from './otimizacoes'

export type Diagnostico =
  | { estado: 'carregando' }
  | { estado: 'indisponivel' }
  | { estado: 'pronto'; resultado: ResultadoDiagnostico; analisadoEm: Date }

const TIPOS: Record<keyof SeriesDiagnostico, string> = {
  cpuUso: 'cpu_uso',
  cpuTemp: 'cpu_temp',
  gpuUso: 'gpu_uso',
  gpuTemp: 'gpu_temp',
  ramUso: 'ram_uso',
}

async function lerSeries(janelaSegundos: number): Promise<SeriesDiagnostico> {
  const chaves = Object.keys(TIPOS) as (keyof SeriesDiagnostico)[]
  const listas = await Promise.all(chaves.map((chave) => consultarHistorico(TIPOS[chave], janelaSegundos)))
  return Object.fromEntries(chaves.map((chave, i) => [chave, listas[i]])) as unknown as SeriesDiagnostico
}

// Reaproveita a lista da tela Liberar RAM (só leitura); falha vira lista vazia
async function lerConsumidores(): Promise<ConsumidorRam[]> {
  try {
    const lista = await invoke<ListaRam>('get_lista_ram')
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
  const [leitura, setLeitura] = useState<{ janela: number; series: SeriesDiagnostico | null; em: Date } | null>(null)
  const [consumidores, setConsumidores] = useState<ConsumidorRam[]>([])

  const coletaParada = cpu.erro || ram.erro || disco.erro
  const respondeu = cpu.metrica !== null && ram.metrica !== null && disco.carregado

  const entrada = useMemo(
    () =>
      leitura?.series && leitura.janela === janelaSegundos
        ? {
            janelaSegundos,
            series: leitura.series,
            swap: ram.metrica
              ? { uso_pct: ram.metrica.swap_uso_pct, total_mb: ram.metrica.swap_total_mb, usada_mb: ram.metrica.swap_usada_mb }
              : null,
            disco: disco.principal
              ? { nome: disco.principal.nome, uso_pct: disco.principal.uso_pct, usado_gb: disco.principal.usado_gb, total_gb: disco.principal.total_gb }
              : null,
            coletaParada,
            limiares,
            consumidoresRam: consumidores,
          }
        : null,
    [leitura, janelaSegundos, ram.metrica, disco.principal, coletaParada, limiares, consumidores],
  )
  const resultado = useMemo(() => (entrada ? analisar(entrada) : null), [entrada])
  const temAchadoRam = resultado?.achados.some((a) => a.id === 'ram') ?? false

  useEffect(() => {
    let ativo = true
    const ler = async () => {
      let series: SeriesDiagnostico | null = null
      try {
        series = await lerSeries(janelaSegundos)
      } catch {
        series = null
      }
      if (ativo) setLeitura({ janela: janelaSegundos, series, em: new Date() })
    }
    void ler()
    const timer = setInterval(ler, REANALISE_MS)
    return () => {
      ativo = false
      clearInterval(timer)
    }
  }, [janelaSegundos])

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
  if (coletaParada) return { estado: 'pronto', resultado: analisar(entradaParada(limiares, janelaSegundos)), analisadoEm: leitura?.em ?? new Date() }
  if (!leitura || leitura.janela !== janelaSegundos) return { estado: 'carregando' }
  if (!resultado || !leitura.series) return { estado: 'indisponivel' }
  return { estado: 'pronto', resultado, analisadoEm: leitura.em }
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
