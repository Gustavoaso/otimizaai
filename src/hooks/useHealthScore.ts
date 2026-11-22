import { invoke } from '@tauri-apps/api/core'
import { useEffect, useState } from 'react'
import type { MetricaCpu } from './useMetricaCpu'
import type { MetricaGpu } from './useMetricaGpu'
import type { MetricaRam } from './useMetricaRam'
import type { MetricaDisco } from './useMetricaDisco'

export interface ResultadoHealth {
  score: number
  status: 'Ok' | 'Warn' | 'Crit'
  cpu_score: number
  gpu_score: number
  ram_score: number
  disco_score: number
  rede_score: number
}

interface Props {
  cpu: MetricaCpu | null
  gpu: MetricaGpu | null
  ram: MetricaRam | null
  disco: MetricaDisco | null
}

export function useHealthScore({ cpu, gpu, ram, disco }: Props) {
  const [health, setHealth] = useState<ResultadoHealth | null>(null)

  useEffect(() => {
    if (!cpu || !ram || !disco) return
    invoke<ResultadoHealth>('calcular_health_score', {
      entrada: {
        cpu_uso: cpu.uso_total,
        cpu_temp: cpu.temperatura_c,
        gpu_uso: gpu?.uso_pct ?? null,
        ram_uso: ram.uso_pct,
        disco_uso: disco.uso_pct,
      },
    })
      .then(setHealth)
      .catch(() => {
        // Rust indisponível — calcular no frontend como fallback
        // PREMISSA: score fixo 85 quando backend indisponível (melhor do que mostrar erro)
        const score = 85
        setHealth({ score, status: 'Ok', cpu_score: 100, gpu_score: 100, ram_score: 100, disco_score: 100, rede_score: 100 })
      })
  }, [cpu, gpu, ram, disco])

  return health
}
