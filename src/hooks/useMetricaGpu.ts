import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'
import { registrarMetrica } from './useHistorico'

export interface MetricaGpu {
  uso_pct: number | null
  temperatura_c: number | null
  vram_usada_mb: number | null
  vram_total_mb: number | null
  nome: string | null
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaGpu(intervalo = 1000) {
  const [metrica, setMetrica] = useState<MetricaGpu | null>(null)
  const [historico, setHistorico] = useState<number[]>([])
  const [erro, setErro] = useState(false)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const m = await invoke<MetricaGpu>('get_metricas_gpu')
        setMetrica(m)
        setErro(false)
        // uso_pct pode ser null quando sysinfo não expõe o dado (Fase 4 integra nvml/Metal)
        setHistorico(prev => [...prev.slice(-(HISTORICO_MAX - 1)), m.uso_pct ?? 0])
        // No histórico só entra o que o sistema entregou de fato
        if (m.uso_pct != null) registrarMetrica('gpu_uso', m.uso_pct)
        if (m.temperatura_c != null) registrarMetrica('gpu_temp', m.temperatura_c)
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

  return { metrica, historico, erro }
}
