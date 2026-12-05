import { createContext, useContext } from 'react'
import type { useMetricaCpu } from './useMetricaCpu'
import type { useMetricaGpu } from './useMetricaGpu'
import type { useMetricaRam } from './useMetricaRam'
import type { useMetricaDisco } from './useMetricaDisco'
import type { useMetricaRede } from './useMetricaRede'

export interface Metricas {
  cpu: ReturnType<typeof useMetricaCpu>
  gpu: ReturnType<typeof useMetricaGpu>
  ram: ReturnType<typeof useMetricaRam>
  disco: ReturnType<typeof useMetricaDisco>
  rede: ReturnType<typeof useMetricaRede>
}

export const ContextoMetricas = createContext<Metricas | null>(null)

export function useMetricas(): Metricas {
  const metricas = useContext(ContextoMetricas)
  if (!metricas) throw new Error('useMetricas precisa estar dentro de ProvedorMetricas')
  return metricas
}
