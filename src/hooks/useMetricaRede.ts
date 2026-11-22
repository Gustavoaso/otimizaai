import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'
import { registrarMetrica } from './useHistorico'

export interface MetricaRede {
  interface: string
  down_bps: number
  up_bps: number
  down_mb_total: number
  up_mb_total: number
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaRede(intervalo = 1000) {
  const [interfaces, setInterfaces] = useState<MetricaRede[]>([])
  const [principal, setPrincipal] = useState<MetricaRede | null>(null)
  const [historicoDown, setHistoricoDown] = useState<number[]>([])
  const [historicoUp, setHistoricoUp] = useState<number[]>([])
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const lista = await invoke<MetricaRede[]>('get_metricas_rede')
        setInterfaces(lista)

        // Principal = interface com maior tráfego combinado (down + up)
        const p = lista.reduce<MetricaRede | null>((maior, iface) => {
          if (!maior) return iface
          const trafegoAtual = iface.down_bps + iface.up_bps
          const trafegoMaior = maior.down_bps + maior.up_bps
          return trafegoAtual > trafegoMaior ? iface : maior
        }, null)

        setPrincipal(p)

        if (p) {
          // Converte bytes/s para Mbps para o gráfico
          const downMbps = p.down_bps / 1_000_000
          setHistoricoDown(prev => [
            ...prev.slice(-(HISTORICO_MAX - 1)),
            downMbps,
          ])
          setHistoricoUp(prev => [
            ...prev.slice(-(HISTORICO_MAX - 1)),
            p.up_bps / 1_000_000,
          ])
          registrarMetrica('rede_down_mbps', downMbps)
        }
      } catch {
        // Rust não disponível em dev web — silencia para não poluir o console
      }
    }

    coletar()
    timerRef.current = setInterval(coletar, intervalo)
    return () => {
      if (timerRef.current) clearInterval(timerRef.current)
    }
  }, [intervalo])

  return { interfaces, principal, historicoDown, historicoUp }
}
