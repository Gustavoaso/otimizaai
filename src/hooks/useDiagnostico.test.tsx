import { act, cleanup, renderHook } from '@testing-library/react'
import type { ReactNode } from 'react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from './ProvedorMetricas'
import { ProvedorLimiares } from './ProvedorLimiares'
import { RESPOSTAS } from '../testes/respostas-tauri'
import { useDiagnostico, TIMEOUT_HORAS_MS } from './useDiagnostico'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

const serie = (valor: number, segundos: number) => Array.from({ length: segundos }, (_, i) => ({ timestamp: i, valor }))
const DISCO = { nome: 'disco-exemplo', ponto_montagem: '/', usado_gb: 300, total_gb: 500, uso_pct: 60, tipo: 'SSD', saude: 'Ok' }
const RAM = { usada_mb: 8192, total_mb: 16384, uso_pct: 50, swap_usada_mb: 0, swap_total_mb: 2048, swap_uso_pct: 0 }

function preparar(comandos: Record<string, unknown> = {}, horas: () => Promise<unknown> = async () => []) {
  const padrao = { ...RESPOSTAS, get_metricas_disco: [DISCO], get_metricas_ram: RAM, get_consumidores_ram: { grupos: [] }, ...comandos } as Record<string, unknown>
  invokeMock.mockImplementation((async (comando: string, args?: Record<string, unknown>) => {
    if (comando === 'get_historico') return args?.tipo === 'cpu_temp' ? serie(55, 300) : serie(30, 300)
    if (comando === 'get_historico_horas') return horas()
    return padrao[comando]
  }) as typeof invoke)
}

const Envoltorio = ({ children }: { children: ReactNode }) => (
  <ProvedorLimiares>
    <ProvedorMetricas>{children}</ProvedorMetricas>
  </ProvedorLimiares>
)

async function montar(janela: number) {
  const r = renderHook(() => useDiagnostico(janela), { wrapper: Envoltorio })
  await act(() => vi.advanceTimersByTimeAsync(1200))
  return r
}

describe('useDiagnostico', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date(2026, 0, 1, 12, 30, 0))
  })
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('começa carregando e termina pronto sem achados quando tudo está calmo', async () => {
    preparar()
    const { result } = renderHook(() => useDiagnostico(300), { wrapper: Envoltorio })
    expect(result.current.estado).toBe('carregando')
    await act(() => vi.advanceTimersByTimeAsync(1200))
    expect(result.current.estado).toBe('pronto')
    if (result.current.estado === 'pronto') expect(result.current.resultado.achados).toEqual([])
  })

  it('lê os consumidores por get_consumidores_ram e nunca por get_lista_ram (só leitura)', async () => {
    preparar({
      get_metricas_ram: { ...RAM, uso_pct: 90, swap_usada_mb: 1024, swap_uso_pct: 50 },
      get_consumidores_ram: { grupos: [{ nome_exibicao: 'app-exemplo', bytes: 500 }] },
    })
    const { result } = await montar(300)
    const chamados = invokeMock.mock.calls.map((c) => c[0])
    expect(chamados).toContain('get_consumidores_ram')
    expect(chamados).not.toContain('get_lista_ram')
    if (result.current.estado !== 'pronto') throw new Error('esperava pronto')
    expect(result.current.resultado.achados.find((a) => a.id === 'ram')?.consumidores).toEqual([{ nome: 'app-exemplo', bytes: 500 }])
  })

  it('a leitura de swap entra nos achados de RAM', async () => {
    preparar({ get_metricas_ram: { ...RAM, uso_pct: 90, swap_usada_mb: 1024, swap_uso_pct: 50 } })
    const { result } = await montar(300)
    expect(result.current.estado).toBe('pronto')
    if (result.current.estado !== 'pronto') return
    const ram = result.current.resultado.achados.find((a) => a.id === 'ram')
    expect(ram?.evidencia.some((e) => e.includes('Swap em uso agora: 50'))).toBe(true)
  })

  it('a leitura de disco entra nos achados quando o volume passa de 90%', async () => {
    preparar({ get_metricas_disco: [{ ...DISCO, uso_pct: 95, usado_gb: 475 }] })
    const { result } = await montar(300)
    expect(result.current.estado).toBe('pronto')
    if (result.current.estado !== 'pronto') return
    const disco = result.current.resultado.achados.find((a) => a.id === 'disco')
    expect(disco?.evidencia.some((e) => e.includes('disco-exemplo'))).toBe(true)
  })

  it('coleta parada: mostra o achado de coleta e ignora o resto', async () => {
    preparar({ get_metricas_cpu: new Error('falhou') })
    invokeMock.mockImplementation((async (comando: string) => {
      if (comando === 'get_metricas_cpu') throw new Error('falhou')
      if (comando === 'get_historico' || comando === 'get_historico_horas') return []
      return ({ ...RESPOSTAS, get_metricas_disco: [DISCO], get_metricas_ram: RAM } as Record<string, unknown>)[comando]
    }) as typeof invoke)
    const { result } = await montar(300)
    expect(result.current.estado).toBe('pronto')
    if (result.current.estado === 'pronto') expect(result.current.resultado.coletaParada).toBe(true)
  })

  it('horas que nunca respondem: na janela de 24 h vira indisponível após o timeout, não fica carregando', async () => {
    preparar({}, () => new Promise(() => {}))
    const { result } = await montar(86_400)
    expect(result.current.estado).toBe('carregando')
    await act(() => vi.advanceTimersByTimeAsync(TIMEOUT_HORAS_MS))
    expect(result.current.estado).toBe('indisponivel')
  })

  it('resposta das horas que chega depois do timeout não altera o estado', async () => {
    let responder: (v: unknown) => void = () => {}
    preparar({}, () => new Promise((r) => (responder = r)))
    const { result } = await montar(86_400)
    await act(() => vi.advanceTimersByTimeAsync(TIMEOUT_HORAS_MS))
    expect(result.current.estado).toBe('indisponivel')
    await act(async () => {
      responder([])
      await vi.advanceTimersByTimeAsync(1000)
    })
    expect(result.current.estado).toBe('indisponivel')
  })

  it('depois do timeout a 2ª consulta de horas (ram_uso) não é iniciada', async () => {
    let responder: (v: unknown) => void = () => {}
    preparar({}, () => new Promise((r) => (responder = r)))
    await montar(86_400)
    await act(() => vi.advanceTimersByTimeAsync(TIMEOUT_HORAS_MS))
    await act(async () => {
      responder([])
      await vi.advanceTimersByTimeAsync(1000)
    })
    const tipos = invokeMock.mock.calls.filter(([c]) => c === 'get_historico_horas').map(([, a]) => (a as { tipo: string }).tipo)
    expect(tipos).toContain('cpu_uso')
    expect(tipos).not.toContain('ram_uso')
  })

  it('horas que falham: janela de 5 min segue pronta, sem as horas', async () => {
    preparar({}, async () => {
      throw new Error('banco')
    })
    const { result } = await montar(300)
    expect(result.current.estado).toBe('pronto')
    if (result.current.estado === 'pronto') expect(result.current.horas).toBeNull()
  })
})
