import { renderHook, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { useMetricaRam } from './useMetricaRam'

// Mock do invoke do Tauri
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue({
    usada_mb: 14336,
    total_mb: 32768,
    uso_pct: 43.75,
    swap_usada_mb: 0,
    swap_total_mb: 0,
    swap_uso_pct: 0,
  }),
}))

describe('useMetricaRam', () => {
  afterEach(() => vi.clearAllMocks())

  it('retorna metrica após invoke', async () => {
    const { result } = renderHook(() => useMetricaRam(10000))
    await waitFor(() => expect(result.current.metrica).not.toBeNull())
    expect(result.current.metrica?.usada_mb).toBe(14336)
    expect(result.current.metrica?.total_mb).toBe(32768)
    expect(result.current.metrica?.uso_pct).toBe(43.75)
    expect(result.current.metrica?.swap_uso_pct).toBe(0)
  })

  it('acumula histórico com uso_pct', async () => {
    const { result } = renderHook(() => useMetricaRam(10000))
    await waitFor(() => expect(result.current.historico.length).toBeGreaterThan(0))
    expect(result.current.historico[0]).toBe(43.75)
  })

  it('formata value em GB corretamente', async () => {
    const { result } = renderHook(() => useMetricaRam(10000))
    await waitFor(() => expect(result.current.metrica).not.toBeNull())
    // 14336 MB / 1024 = 14.0 GB
    const valorGb = ((result.current.metrica?.usada_mb ?? 0) / 1024).toFixed(1)
    expect(valorGb).toBe('14.0')
  })
})
