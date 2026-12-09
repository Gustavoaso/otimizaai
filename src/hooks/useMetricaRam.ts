import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'

export interface MetricaRam {
  usada_mb: number
  total_mb: number
  uso_pct: number
  swap_usada_mb: number
  swap_total_mb: number
  swap_uso_pct: number
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaRam(intervalo = 1000) {
  const [metrica, setMetrica] = useState<MetricaRam | null>(null)
  const [historico, setHistorico] = useState<(number | null)[]>([])
  const [erro, setErro] = useState(false)
  const [lidoEm, setLidoEm] = useState<Date | null>(null)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const m = await invoke<MetricaRam>('get_metricas_ram')
        setMetrica(m)
        setLidoEm(new Date())
        setErro(false)
        setHistorico(prev => [...prev.slice(-(HISTORICO_MAX - 1)), m.uso_pct])
      } catch {
        setErro(true)
        // null marca a coleta sem dado: a curva do card é interrompida ali
        setHistorico(prev => [...prev.slice(-(HISTORICO_MAX - 1)), null])
        // Rust não disponível em dev web — silencia para não poluir o console
      }
    }

    coletar()
    timerRef.current = setInterval(coletar, intervalo)
    return () => {
      if (timerRef.current) clearInterval(timerRef.current)
    }
  }, [intervalo])

  return { metrica, historico, erro, lidoEm }
}
