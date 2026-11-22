import { renderHook, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { useMetricaGpu } from './useMetricaGpu'

// Mock do invoke do Tauri
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue({
    uso_pct: 58.0,
    temperatura_c: 72.0,
    vram_usada_mb: 4096,
    vram_total_mb: 8192,
    nome: 'Test GPU',
  }),
}))

describe('useMetricaGpu', () => {
  afterEach(() => vi.clearAllMocks())

  it('retorna metrica após invoke', async () => {
    const { result } = renderHook(() => useMetricaGpu(10000))
    await waitFor(() => expect(result.current.metrica).not.toBeNull())
    expect(result.current.metrica?.uso_pct).toBe(58.0)
    expect(result.current.metrica?.nome).toBe('Test GPU')
  })

  it('acumula histórico com uso_pct', async () => {
    const { result } = renderHook(() => useMetricaGpu(10000))
    await waitFor(() => expect(result.current.historico.length).toBeGreaterThan(0))
    expect(result.current.historico[0]).toBe(58.0)
  })

  it('retorna 0 no histórico quando uso_pct é null', async () => {
    const { invoke } = await import('@tauri-apps/api/core')
    vi.mocked(invoke).mockResolvedValueOnce({
      uso_pct: null,
      temperatura_c: null,
      vram_usada_mb: null,
      vram_total_mb: null,
      nome: null,
    })

    const { result } = renderHook(() => useMetricaGpu(10000))
    await waitFor(() => expect(result.current.historico.length).toBeGreaterThan(0))
    expect(result.current.historico[0]).toBe(0)
  })
})
