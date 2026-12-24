import { invoke } from '@tauri-apps/api/core'
import { useEffect, useRef, useState } from 'react'

export interface MetricaDisco {
  nome: string
  ponto_montagem: string
  usado_gb: number
  total_gb: number
  uso_pct: number
  tipo: string
  saude: 'Ok' | 'Warn' | 'Crit' | 'Desconhecido'
  /** MB/s desde a coleta anterior (RN14g); null = sem leitura, nunca 0 */
  leitura_mb_s: number | null
  escrita_mb_s: number | null
}

// PREMISSA: 60 pontos = 60 s a 1 s/ponto; suficiente para o gráfico do dashboard
const HISTORICO_MAX = 60

export function useMetricaDisco(intervalo = 1000) {
  const [discos, setDiscos] = useState<MetricaDisco[]>([])
  const [principal, setPrincipal] = useState<MetricaDisco | null>(null)
  const [historico, setHistorico] = useState<(number | null)[]>([])
  const [carregado, setCarregado] = useState(false)
  const [erro, setErro] = useState(false)
  const [lidoEm, setLidoEm] = useState<Date | null>(null)
  const timerRef = useRef<ReturnType<typeof setInterval> | null>(null)

  useEffect(() => {
    const coletar = async () => {
      try {
        const lista = await invoke<MetricaDisco[]>('get_metricas_disco')
        setDiscos(lista)
        setLidoEm(new Date())
        setCarregado(true)
        setErro(false)

        // Principal = disco com maior total_gb (ou o primeiro da lista)
        const p = lista.reduce<MetricaDisco | null>((maior, d) => {
          if (!maior) return d
          return d.total_gb > maior.total_gb ? d : maior
        }, null)

        setPrincipal(p)

        setHistorico(prev => [...prev.slice(-(HISTORICO_MAX - 1)), p?.uso_pct ?? null])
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

  return { discos, principal, historico, carregado, erro, lidoEm }
}
