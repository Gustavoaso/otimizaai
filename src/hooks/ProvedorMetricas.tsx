import type { ReactNode } from 'react'
import { ContextoMetricas } from './metricas'
import { useMetricaCpu } from './useMetricaCpu'
import { useMetricaGpu } from './useMetricaGpu'
import { useMetricaRam } from './useMetricaRam'
import { useMetricaDisco } from './useMetricaDisco'
import { useMetricaRede } from './useMetricaRede'

// Único ponto que faz polling (RN01/RN11). Também mantém o consumo de rede correto:
// o Rust calcula a banda pela diferença desde a última chamada, então só pode haver um leitor.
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
