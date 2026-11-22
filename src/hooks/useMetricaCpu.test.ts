import { renderHook, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { useMetricaCpu } from './useMetricaCpu'

// Mock do invoke do Tauri
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue({
    uso_total: 55.0,
    uso_por_nucleo: [50.0, 60.0],
    frequencia_mhz: 3200,
    temperatura_c: 70.0,
    num_nucleos_fisicos: 1,
    num_nucleos_logicos: 2,
  }),
}))

describe('useMetricaCpu', () => {
  afterEach(() => vi.clearAllMocks())

  it('retorna metrica após invoke', async () => {
    const { result } = renderHook(() => useMetricaCpu(10000))
    await waitFor(() => expect(result.current.metrica).not.toBeNull())
    expect(result.current.metrica?.uso_total).toBe(55.0)
  })

  it('acumula histórico', async () => {
    const { result } = renderHook(() => useMetricaCpu(10000))
    await waitFor(() => expect(result.current.historico.length).toBeGreaterThan(0))
    expect(result.current.historico[0]).toBe(55.0)
  })

  it('retorna frequencia_mhz corretamente', async () => {
    const { result } = renderHook(() => useMetricaCpu(10000))
    await waitFor(() => expect(result.current.metrica).not.toBeNull())
    expect(result.current.metrica?.frequencia_mhz).toBe(3200)
  })

  it('retorna temperatura_c corretamente', async () => {
    const { result } = renderHook(() => useMetricaCpu(10000))
    await waitFor(() => expect(result.current.metrica).not.toBeNull())
    expect(result.current.metrica?.temperatura_c).toBe(70.0)
  })
})
