import type { ReactNode } from 'react'
import { ContextoMetricas } from './metricas'
import { useMetricaCpu } from './useMetricaCpu'
import { useMetricaGpu } from './useMetricaGpu'
import { useMetricaRam } from './useMetricaRam'
import { useMetricaDisco } from './useMetricaDisco'
import { useMetricaRede } from './useMetricaRede'

// Único ponto da UI que faz polling (RN01/RN11). Quem lê os sensores e grava o histórico é a
// tarefa do Rust; os commands só devolvem a última amostra dela.
export function ProvedorMetricas({ children }: { children: ReactNode }) {
  const cpu = useMetricaCpu()
  const gpu = useMetricaGpu()
  const ram = useMetricaRam()
  const disco = useMetricaDisco()
  const rede = useMetricaRede()

  return (
    <ContextoMetricas.Provider value={{ cpu, gpu, ram, disco, rede }}>
      {children}
    </ContextoMetricas.Provider>
  )
}
