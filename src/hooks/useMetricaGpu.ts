import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'

export interface MetricaGpu {
  uso_pct: number | null
  uso_motivo?: string | null
  uso_detalhe_tecnico?: string | null
  temperatura_c: number | null
  temperatura_motivo?: string | null
  vram_usada_mb: number | null
  vram_total_mb: number | null
  nome: string | null
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaGpu(intervalo = 1000) {
  const [metrica, setMetrica] = useState<MetricaGpu | null>(null)
  const [historico, setHistorico] = useState<(number | null)[]>([])
  const [historicoTemp, setHistoricoTemp] = useState<(number | null)[]>([])
  const [erro, setErro] = useState(false)
  const [lidoEm, setLidoEm] = useState<Date | null>(null)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const m = await invoke<MetricaGpu>('get_metricas_gpu')
        setMetrica(m)
        setLidoEm(new Date())
        setErro(false)
        const temp = m.temperatura_c
        setHistoricoTemp(prev => (temp == null ? [] : [...prev.slice(-(HISTORICO_MAX - 1)), temp]))
        // uso_pct é null sem leitura (o motivo vem em uso_motivo)
        // Sem leitura não há ponto: zero seria um valor inventado, e a curva recomeça depois
        setHistorico(prev => (m.uso_pct == null ? [] : [...prev.slice(-(HISTORICO_MAX - 1)), m.uso_pct]))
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
