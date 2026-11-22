import { renderHook, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { useMetricaDisco } from './useMetricaDisco'

// Mock do invoke do Tauri
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue([
    { nome: 'disk0', ponto_montagem: '/', usado_gb: 342.5, total_gb: 500.0, uso_pct: 68.5, tipo: 'SSD', saude: 'Ok' },
    { nome: 'disk1', ponto_montagem: '/Volumes/Data', usado_gb: 100.0, total_gb: 200.0, uso_pct: 50.0, tipo: 'HDD', saude: 'Ok' },
  ]),
}))

describe('useMetricaDisco', () => {
  afterEach(() => vi.clearAllMocks())

  it('retorna lista de discos após invoke', async () => {
    const { result } = renderHook(() => useMetricaDisco(10000))
    await waitFor(() => expect(result.current.discos.length).toBeGreaterThan(0))
    expect(result.current.discos).toHaveLength(2)
    expect(result.current.discos[0]?.nome).toBe('disk0')
    expect(result.current.discos[1]?.nome).toBe('disk1')
  })

  it('principal é o disco com maior total_gb (disk0, 500 GB)', async () => {
    const { result } = renderHook(() => useMetricaDisco(10000))
    await waitFor(() => expect(result.current.principal).not.toBeNull())
    expect(result.current.principal?.nome).toBe('disk0')
    expect(result.current.principal?.total_gb).toBe(500.0)
  })

  it('acumula histórico com uso_pct do principal', async () => {
    const { result } = renderHook(() => useMetricaDisco(10000))
    await waitFor(() => expect(result.current.historico.length).toBeGreaterThan(0))
    expect(result.current.historico[0]).toBe(68.5)
  })
})
