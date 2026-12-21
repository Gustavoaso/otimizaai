import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'

export interface MetricaCpu {
  uso_total: number | null // null sem leitura: o motivo vem em uso_motivo (nunca 0 inventado)
  uso_por_nucleo: number[]
  uso_motivo?: string | null
  uso_detalhe_tecnico?: string | null
  uso_fonte?: string
  frequencia_mhz: number
  temperatura_c: number | null
  temperatura_motivo?: string | null
  num_nucleos_fisicos: number
  num_nucleos_logicos: number
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaCpu(intervalo = 1000) {
  const [metrica, setMetrica] = useState<MetricaCpu | null>(null)
  const [historico, setHistorico] = useState<(number | null)[]>([])
  const [historicoTemp, setHistoricoTemp] = useState<(number | null)[]>([])
  const [erro, setErro] = useState(false)
  const [lidoEm, setLidoEm] = useState<Date | null>(null)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const m = await invoke<MetricaCpu>('get_metricas_cpu')
        setMetrica(m)
        setLidoEm(new Date())
        setErro(false)
        const temp = m.temperatura_c
        setHistoricoTemp(prev => (temp == null ? [] : [...prev.slice(-(HISTORICO_MAX - 1)), temp]))
        // Sem leitura não há ponto: a curva recomeça depois
        setHistorico(prev => (m.uso_total == null ? [] : [...prev.slice(-(HISTORICO_MAX - 1)), m.uso_total]))
      } catch {
        setErro(true)
        // null marca a coleta sem dado: a curva do card é interrompida ali
        setHistorico(prev => [...prev.slice(-(HISTORICO_MAX - 1)), null])
        setHistoricoTemp(prev => [...prev.slice(-(HISTORICO_MAX - 1)), null])
        // Rust não disponível em dev web — silencia para não poluir o console
      }
    }

    coletar()
    timerRef.current = setInterval(coletar, intervalo)
    return () => {
      if (timerRef.current) clearInterval(timerRef.current)
    }
  }, [intervalo])

  return { metrica, historico, historicoTemp, erro, lidoEm }
}
