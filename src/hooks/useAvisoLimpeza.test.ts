import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, renderHook, waitFor } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { useAvisoSemanalLimpeza, useConfigAvisoLimpeza } from './useAvisoLimpeza'
import { responderLimpeza } from '../testes/limpeza-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

describe('useAvisoSemanalLimpeza', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    // Sábado 12/12/2026, 10:30
    vi.setSystemTime(new Date(2026, 11, 12, 10, 30))
    invokeMock.mockImplementation(responderLimpeza())
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('pergunta ao abrir e a cada minuto, mandando a hora local', async () => {
    renderHook(() => useAvisoSemanalLimpeza())
    expect(invokeMock).toHaveBeenCalledWith('verificar_aviso_limpeza', {
      agoraLocal: { dia_semana: 6, hora: 10, minuto: 30, data: 20261212 },
    })
    await act(() => vi.advanceTimersByTimeAsync(60_000))
    expect(invokeMock).toHaveBeenCalledTimes(2)
  })

  it('não empilha outra pergunta enquanto a anterior não respondeu', async () => {
    let soltar: (v: unknown) => void = () => {}
    invokeMock.mockImplementation(() => new Promise(r => (soltar = r)))
    renderHook(() => useAvisoSemanalLimpeza())
    await act(() => vi.advanceTimersByTimeAsync(180_000))
    expect(invokeMock).toHaveBeenCalledTimes(1)
    await act(async () => soltar(null))
    await act(() => vi.advanceTimersByTimeAsync(60_000))
    expect(invokeMock).toHaveBeenCalledTimes(2)
  })

  it('falha do backend não derruba nada e a checagem continua', async () => {
    invokeMock.mockImplementation(responderLimpeza({}, { verificar_aviso_limpeza: 'erro' }))
    renderHook(() => useAvisoSemanalLimpeza())
    await act(() => vi.advanceTimersByTimeAsync(120_000))
    expect(invokeMock).toHaveBeenCalledTimes(3)
  })

  it('para de perguntar ao sair', async () => {
    const { unmount } = renderHook(() => useAvisoSemanalLimpeza())
    unmount()
    await act(() => vi.advanceTimersByTimeAsync(180_000))
    expect(invokeMock).toHaveBeenCalledTimes(1)
  })
})

describe('useConfigAvisoLimpeza', () => {
  beforeEach(() => vi.clearAllMocks())

  it('carrega a configuração (desligada, 1.000 MB por padrão)', async () => {
    invokeMock.mockImplementation(responderLimpeza())
    const { result } = renderHook(() => useConfigAvisoLimpeza())
    expect(result.current.estado).toBe('carregando')
    await waitFor(() => expect(result.current.estado).toBe('pronta'))
    expect(result.current.config).toEqual({ ativa: false, modo: 'so_aviso', limite_mb: 1000 })
  })

  it('salvar manda { config } e passa a mostrar o valor gravado', async () => {
    invokeMock.mockImplementation(responderLimpeza())
    const { result } = renderHook(() => useConfigAvisoLimpeza())
    await waitFor(() => expect(result.current.estado).toBe('pronta'))
    let ok = false
    await act(async () => {
      ok = await result.current.salvar({ ativa: true, modo: 'so_aviso', limite_mb: 2500 })
    })
    expect(ok).toBe(true)
    expect(invokeMock).toHaveBeenCalledWith('salvar_config_limpeza_automatica', {
      config: { ativa: true, modo: 'so_aviso', limite_mb: 2500 },
    })
    expect(result.current.config.limite_mb).toBe(2500)
  })

  it('recusa do backend mantém o valor antigo e mostra o motivo', async () => {
    invokeMock.mockImplementation(responderLimpeza({}, { salvar_config_limpeza_automatica: 'Limite fora da faixa.' }))
    const { result } = renderHook(() => useConfigAvisoLimpeza())
    await waitFor(() => expect(result.current.estado).toBe('pronta'))
    let ok = true
    await act(async () => {
      ok = await result.current.salvar({ ativa: true, modo: 'so_aviso', limite_mb: 5 })
    })
    expect(ok).toBe(false)
    expect(result.current.erroSalvar).toBe('Limite fora da faixa.')
    expect(result.current.config.limite_mb).toBe(1000)
  })

  it('falha ao ler vira estado de erro', async () => {
    invokeMock.mockImplementation(responderLimpeza({}, { get_config_limpeza_automatica: 'x' }))
    const { result } = renderHook(() => useConfigAvisoLimpeza())
    await waitFor(() => expect(result.current.estado).toBe('erro'))
  })
})
