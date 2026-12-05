import { renderHook, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { useMetricaRede } from './useMetricaRede'

// Mock do invoke do Tauri
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue([
    { interface: 'en0', down_bps: 5_000_000, up_bps: 1_000_000, down_mb_total: 1024, up_mb_total: 256 },
    { interface: 'lo0', down_bps: 0, up_bps: 0, down_mb_total: 0, up_mb_total: 0 },
  ]),
}))

describe('useMetricaRede', () => {
  afterEach(() => vi.clearAllMocks())

  it('retorna lista de interfaces após invoke', async () => {
    const { result } = renderHook(() => useMetricaRede(10000))
    await waitFor(() => expect(result.current.interfaces.length).toBeGreaterThan(0))
    expect(result.current.interfaces).toHaveLength(2)
    expect(result.current.interfaces[0]?.interface).toBe('en0')
    expect(result.current.interfaces[1]?.interface).toBe('lo0')
  })

  it('principal é a interface com maior tráfego (en0)', async () => {
    const { result } = renderHook(() => useMetricaRede(10000))
    await waitFor(() => expect(result.current.principal).not.toBeNull())
    expect(result.current.principal?.interface).toBe('en0')
  })

  it('acumula historicoDown em Mbps (5_000_000 bytes/s x 8 / 1_000_000 = 40)', async () => {
    const { result } = renderHook(() => useMetricaRede(10000))
    await waitFor(() => expect(result.current.historicoDown.length).toBeGreaterThan(0))
    expect(result.current.historicoDown[0]).toBe(40)
  })
})
