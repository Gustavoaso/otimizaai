import { renderHook, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { useHealthScore } from './useHealthScore'
import type { MetricaCpu } from './useMetricaCpu'
import type { MetricaGpu } from './useMetricaGpu'
import type { MetricaRam } from './useMetricaRam'
import type { MetricaDisco } from './useMetricaDisco'

const invocarMock = vi.fn()

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invocarMock(...args),
}))

const RESULTADO_SAUDE = {
  score: 92,
  status: 'Ok' as const,
  cpu_score: 100,
  gpu_score: 100,
  ram_score: 100,
  disco_score: 100,
}

const CPU_MOCK: MetricaCpu = {
  uso_total: 50,
  uso_por_nucleo: [50],
  frequencia_mhz: 3600,
  temperatura_c: 60,
  num_nucleos_fisicos: 4,
  num_nucleos_logicos: 8,
}

const GPU_MOCK: MetricaGpu = {
  uso_pct: 40,
  temperatura_c: 55,
  vram_usada_mb: 2048,
  vram_total_mb: 8192,
  nome: 'GPU Teste',
}

const RAM_MOCK: MetricaRam = {
  usada_mb: 8192,
  total_mb: 16384,
  uso_pct: 50,
  swap_usada_mb: 0,
  swap_total_mb: 4096,
  swap_uso_pct: 0,
}

const DISCO_MOCK: MetricaDisco = {
  nome: 'sda',
  ponto_montagem: '/',
  usado_gb: 100,
  total_gb: 500,
  uso_pct: 20,
  tipo: 'SSD',
  saude: 'Ok',
  leitura_mb_s: null,
  escrita_mb_s: null,
}

describe('useHealthScore', () => {
  afterEach(() => vi.clearAllMocks())

  it('retorna null enquanto cpu, ram ou disco são null', () => {
    invocarMock.mockResolvedValue(RESULTADO_SAUDE)
    const { result } = renderHook(() =>
      useHealthScore({ cpu: null, gpu: null, ram: null, disco: null })
    )
    expect(result.current.health).toBeNull()
  })

  it('retorna null quando apenas cpu está ausente', () => {
    invocarMock.mockResolvedValue(RESULTADO_SAUDE)
    const { result } = renderHook(() =>
      useHealthScore({ cpu: null, gpu: GPU_MOCK, ram: RAM_MOCK, disco: DISCO_MOCK })
    )
    expect(result.current.health).toBeNull()
  })

  it('retorna resultado do invoke quando todos os dados estão disponíveis', async () => {
    invocarMock.mockResolvedValue(RESULTADO_SAUDE)
    const { result } = renderHook(() =>
      useHealthScore({ cpu: CPU_MOCK, gpu: GPU_MOCK, ram: RAM_MOCK, disco: DISCO_MOCK })
    )
    await waitFor(() => expect(result.current.health).not.toBeNull())
    expect(result.current.health?.score).toBe(92)
    expect(result.current.health?.status).toBe('Ok')
    expect(result.current.health?.cpu_score).toBe(100)
  })

  it('não inventa score quando o cálculo falha', async () => {
    invocarMock.mockRejectedValue(new Error('Rust indisponível'))
    const { result } = renderHook(() =>
      useHealthScore({ cpu: CPU_MOCK, gpu: GPU_MOCK, ram: RAM_MOCK, disco: DISCO_MOCK })
    )
    await waitFor(() => expect(result.current.erro).toBe(true))
    expect(result.current.health).toBeNull()
  })

  it('descarta o score quando uma leitura obrigatória some', async () => {
    invocarMock.mockResolvedValue(RESULTADO_SAUDE)
    const completo = { cpu: CPU_MOCK, gpu: GPU_MOCK, ram: RAM_MOCK, disco: DISCO_MOCK }
    const { result, rerender } = renderHook((entrada) => useHealthScore(entrada), {
      initialProps: completo as Parameters<typeof useHealthScore>[0],
    })
    await waitFor(() => expect(result.current.health).not.toBeNull())
    rerender({ ...completo, ram: null })
    expect(result.current.health).toBeNull()
  })
})
