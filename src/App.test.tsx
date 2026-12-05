import { describe, it, expect, vi, afterEach, beforeEach } from 'vitest'
import { act, fireEvent, render, screen, cleanup } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import App from './App'
import { responderComando } from './testes/respostas-tauri'

// Mock Tauri API — não há IPC em testes unitários
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}))

const invokeMock = vi.mocked(invoke)

function tiposGravados() {
  return invokeMock.mock.calls
    .filter(([comando]) => comando === 'registrar_metrica')
    .map(([, args]) => (args as { tipo: string }).tipo)
}

function chamadas(nome: string) {
  return invokeMock.mock.calls.filter(([comando]) => comando === nome).length
}

describe('App', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    invokeMock.mockImplementation(responderComando())
  })

  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('renderiza sem erros', async () => {
    render(<App />)
    await act(() => vi.advanceTimersByTimeAsync(0))
    // Verifica que o app renderizou mostrando o logotipo (texto distribuído entre nós)
    const logo = screen.getByText((_content, element) => element?.textContent === 'OtimizaAí')
    expect(logo).toBeInTheDocument()
  })

  it.each([
    ['CPU', 'Uso por núcleo'],
    ['GPU', 'Memória de vídeo'],
    ['RAM', 'Memória e swap'],
    ['Disco', 'Volumes'],
    ['Rede', 'Interfaces'],
  ])('o item %s da sidebar abre a tela de detalhe', async (item, secao) => {
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: item }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('heading', { level: 1, name: item })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: secao })).toBeInTheDocument()
  })

  it('não mostra horário de atualização sem nenhuma leitura', async () => {
    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    render(<App />)
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByLabelText('Última atualização')).toHaveTextContent('Sem leitura')
  })

  it('o horário é o da última leitura que respondeu, e para se a coleta parar', async () => {
    vi.setSystemTime(new Date(2026, 0, 1, 12, 0, 0))
    render(<App />)
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(screen.getByLabelText('Última atualização')).toHaveTextContent('12:00:01')

    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByLabelText('Última atualização')).toHaveTextContent('12:00:01')
  })

  it('continua gravando o histórico fora da Visão Geral', async () => {
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'Configurações' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    invokeMock.mockClear()

    await act(() => vi.advanceTimersByTimeAsync(1000))

    expect(tiposGravados().sort()).toEqual([
      'cpu_temp',
      'cpu_uso',
      'disco_uso',
      'ram_uso',
      'rede_down_mbps',
      'rede_up_mbps',
    ])
  })

  it('coleta cada métrica uma única vez por segundo em qualquer tela (RN11)', async () => {
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'CPU' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    invokeMock.mockClear()

    await act(() => vi.advanceTimersByTimeAsync(1000))

    for (const nome of ['cpu', 'gpu', 'ram', 'disco', 'rede']) {
      expect(chamadas(`get_metricas_${nome}`)).toBe(1)
    }
  })
})
