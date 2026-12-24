import { describe, it, expect, vi, afterEach, beforeEach } from 'vitest'
import { act, fireEvent, render, screen, cleanup } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import App from './App'
import { responderComando } from './testes/respostas-tauri'
import { PLANO } from './testes/limpeza-simulado'
import { AJUSTES, INICIALIZACAO, LISTA_RAM } from './testes/otimizacoes-simulado'

// Mock Tauri API — não há IPC em testes unitários
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}))

const invokeMock = vi.mocked(invoke)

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
    // Verifica que o app renderizou mostrando o logotipo e a Visão Geral
    expect(screen.getByText('OtimizaAí')).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 1, name: 'Visão Geral' })).toBeInTheDocument()
  })

  it.each([
    ['CPU', /^Threads/],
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

  it('o item Limpeza de disco da sidebar abre a tela com as sugestões', async () => {
    invokeMock.mockImplementation(responderComando({ gerar_plano_limpeza: PLANO }))
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'Limpeza de disco' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('heading', { level: 1, name: 'Limpeza de disco' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Temporários do usuário' })).toBeInTheDocument()
  })

  it('pergunta ao backend pelo aviso semanal da Limpeza mesmo fora da tela Limpeza', async () => {
    render(<App />)
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(chamadas('verificar_aviso_limpeza')).toBe(1)
  })

  it('o item Explorar disco da sidebar abre a tela (escolher pasta, só leitura)', async () => {
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'Explorar disco' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('heading', { level: 1, name: 'Explorar disco' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { level: 2, name: 'Escolha uma pasta para analisar' })).toBeInTheDocument()
    expect(screen.getByText('Só leitura')).toBeInTheDocument()
  })

  it('o item Otimizações da sidebar abre a tela com os ajustes', async () => {
    invokeMock.mockImplementation(responderComando({ get_ajustes: AJUSTES, get_inicializacao: INICIALIZACAO }))
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'Otimizações' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('heading', { level: 1, name: 'Otimizações' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: /Desempenho/ })).toBeInTheDocument()
  })

  it('o item Liberar RAM da sidebar abre a lista de programas, nada marcado', async () => {
    invokeMock.mockImplementation(responderComando({ get_lista_ram: LISTA_RAM }))
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'Liberar RAM' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('heading', { level: 1, name: 'Liberar RAM' })).toBeInTheDocument()
    expect(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' })).not.toBeChecked()
  })

  it('a Visão Geral diz há quantos segundos foi a última leitura, e não inventa horário sem leitura', async () => {
    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    render(<App />)
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByText('Sem leitura', { selector: 'span' })).toBeInTheDocument()
    cleanup()

    invokeMock.mockImplementation(responderComando())
    render(<App />)
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(screen.getByText('Atualizado há 0 s')).toBeInTheDocument()
    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByText('Atualizado há 3 s')).toBeInTheDocument()
  })

  it('não mostra horário de atualização sem nenhuma leitura', async () => {
    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    render(<App />)
    // A CPU tem cabeçalho próprio (mockup R2); o horário comum é conferido na GPU
    fireEvent.click(screen.getByRole('button', { name: 'GPU' }))
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByLabelText('Última atualização')).toHaveTextContent('Sem leitura')
  })

  it('o horário é o da última leitura que respondeu, e para se a coleta parar', async () => {
    vi.setSystemTime(new Date(2026, 0, 1, 12, 0, 0))
    render(<App />)
    fireEvent.click(screen.getByRole('button', { name: 'GPU' }))
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(screen.getByLabelText('Última atualização')).toHaveTextContent('12:00:01')

    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByLabelText('Última atualização')).toHaveTextContent('12:00:01')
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
