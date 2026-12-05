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

// O Rust entrega down_bps/up_bps em bytes por segundo (coleta/rede.rs); Mbps são megabits
export function paraMbps(bytesPorSegundo: number): number {
  return (bytesPorSegundo * 8) / 1_000_000
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaRede(intervalo = 1000) {
  const [interfaces, setInterfaces] = useState<MetricaRede[]>([])
  const [principal, setPrincipal] = useState<MetricaRede | null>(null)
  const [historicoDown, setHistoricoDown] = useState<number[]>([])
  const [historicoUp, setHistoricoUp] = useState<number[]>([])
  const [carregado, setCarregado] = useState(false)
  const [erro, setErro] = useState(false)
  const [lidoEm, setLidoEm] = useState<Date | null>(null)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const lista = await invoke<MetricaRede[]>('get_metricas_rede')
        setInterfaces(lista)
        setLidoEm(new Date())
        setCarregado(true)
        setErro(false)

        // Principal = interface com maior tráfego combinado (down + up)
        const p = lista.reduce<MetricaRede | null>((maior, iface) => {
          if (!maior) return iface
          const trafegoAtual = iface.down_bps + iface.up_bps
          const trafegoMaior = maior.down_bps + maior.up_bps
          return trafegoAtual > trafegoMaior ? iface : maior
        }, null)

        setPrincipal(p)

        if (p) {
          const downMbps = paraMbps(p.down_bps)
          const upMbps = paraMbps(p.up_bps)
          setHistoricoDown(prev => [
            ...prev.slice(-(HISTORICO_MAX - 1)),
            downMbps,
          ])
          setHistoricoUp(prev => [
            ...prev.slice(-(HISTORICO_MAX - 1)),
            upMbps,
          ])
          registrarMetrica('rede_down_mbps', downMbps)
          registrarMetrica('rede_up_mbps', upMbps)
        }
      } catch {
        setErro(true)
        // Rust não disponível em dev web — silencia para não poluir o console
      }
    }

    coletar()
    timerRef.current = setInterval(coletar, intervalo)
    return () => {
      if (timerRef.current) clearInterval(timerRef.current)
    }
  }, [intervalo])

  return { interfaces, principal, historicoDown, historicoUp, carregado, erro, lidoEm }
}
