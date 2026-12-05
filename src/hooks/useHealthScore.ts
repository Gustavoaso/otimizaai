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

interface EstadoHealth {
  health: ResultadoHealth | null
  erro: boolean // o cálculo foi pedido e não respondeu
}

const SEM_SCORE: EstadoHealth = { health: null, erro: false }

export function useHealthScore({ cpu, gpu, ram, disco }: Props): EstadoHealth {
  const [estado, setEstado] = useState(SEM_SCORE)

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
      .then((health) => setEstado({ health, erro: false }))
      .catch(() => setEstado({ health: null, erro: true }))
  }, [cpu, gpu, ram, disco])

  // Sem as leituras obrigatórias, um score anterior não vale mais
  return cpu && ram && disco ? estado : SEM_SCORE
}
