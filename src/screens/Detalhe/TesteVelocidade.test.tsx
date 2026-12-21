import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { responderComando } from '../../testes/respostas-tauri'
import { DetalheRede } from './DetalheRede'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const listenMock = vi.mocked(listen)
// Valores fictícios
const MEDIDO = {
  estado: 'concluido',
  sustentada_mbps: 287.63,
  pico_mbps: 301.2,
  bytes: 361_400_000,
  segundos: 9,
  conexoes: 4,
  limitado_pelo_teto: false,
}

const chamadasDe = (comando: string) => invokeMock.mock.calls.filter(([c]) => c === comando)

async function abrir(trocas: Record<string, unknown> = {}) {
  invokeMock.mockImplementation(responderComando(trocas))
  render(
    <ProvedorMetricas>
      <DetalheRede />
    </ProvedorMetricas>,
  )
  await act(() => vi.advanceTimersByTimeAsync(0))
}

const clicar = async (nome: string) => {
  fireEvent.click(screen.getByRole('button', { name: nome }))
  await act(() => vi.advanceTimersByTimeAsync(0))
}

describe('speed test de download na tela de Rede (RN08a, D-061, D-077)', () => {
  let desligar = vi.fn()
  let emitirProgresso: (payload: unknown) => void = () => {}
  beforeEach(() => {
    vi.useFakeTimers()
    desligar = vi.fn()
    listenMock.mockImplementation(async (nome, aoReceber) => {
      if (nome === 'download-progresso') emitirProgresso = payload => aoReceber({ event: nome, id: 0, payload })
      return desligar
    })
  })
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('clicar abre o diálogo com destino, IP, custo até 2 GB, 4 conexões e cancelar, sem chamar o comando', async () => {
    await abrir()
    await clicar('Testar velocidade')
    const dialogo = screen.getByRole('dialog', { name: 'Testar a velocidade?' })
    expect(dialogo).toHaveTextContent('speed.cloudflare.com')
    expect(dialogo).toHaveTextContent('Seu endereço IP chega a esse servidor.')
    expect(dialogo).toHaveTextContent('até 2 GB')
    expect(dialogo).toHaveTextContent('1,2 GB')
    expect(dialogo).toHaveTextContent('cerca de 10 s com 4 conexões')
    expect(dialogo).toHaveTextContent('cancelar a qualquer momento')
    expect(chamadasDe('testar_download')).toHaveLength(0)
  })

  it('Cancelar e Esc fecham o diálogo sem invocar o teste', async () => {
    await abrir({ testar_download: MEDIDO })
    await clicar('Testar velocidade')
    await clicar('Cancelar')
    expect(screen.queryByRole('dialog')).toBeNull()
    await clicar('Testar velocidade')
    fireEvent.keyDown(document, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(chamadasDe('testar_download')).toHaveLength(0)
  })

  it('Continuar invoca o teste só com o aval e mostra sustentada, pico, dados gastos e o rótulo honesto', async () => {
    await abrir({ testar_download: MEDIDO })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(chamadasDe('testar_download')).toEqual([['testar_download', { consentimento: true }]])
    expect(screen.getByText('287,6 Mbps', { selector: 'dd' })).toBeInTheDocument()
    expect(screen.getByText('301,2 Mbps', { selector: 'dd' })).toBeInTheDocument()
    expect(screen.getByText('361 MB', { selector: 'dd' })).toBeInTheDocument()
    expect(screen.getByText(/Medido contra a Cloudflare com 4 conexões; seu provedor pode ter outro limite/)).toBeInTheDocument()
    expect(screen.getByText('Concluído')).toBeInTheDocument()
    expect(screen.queryByText(/limitado pelo teto/)).toBeNull()
    expect(screen.queryByText(/acima de/)).toBeNull()
  })

  it('bateu no teto de dados: diz "limitado pelo teto do teste" e nunca "acima de"', async () => {
    await abrir({ testar_download: { ...MEDIDO, bytes: 2_000_000_000, limitado_pelo_teto: true } })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByText(/limitado pelo teto do teste/)).toBeInTheDocument()
    expect(screen.getByText('2.000 MB', { selector: 'dd' })).toBeInTheDocument()
    expect(screen.queryByText(/acima de/)).toBeNull()
  })

  it('mostra a velocidade de cada segundo ao vivo, marca o aquecimento e solta o ouvinte ao terminar', async () => {
    let responder: (v: unknown) => void = () => {}
    const base = responderComando()
    invokeMock.mockImplementation(async (comando: string) =>
      comando === 'testar_download' ? new Promise(r => (responder = r)) : base(comando),
    )
    render(
      <ProvedorMetricas>
        <DetalheRede />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(0))
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByRole('status')).toHaveTextContent('conectando')
    await act(async () => emitirProgresso({ segundo: 1, mbps: 80.5, bytes: 10_000_000, aquecendo: true }))
    expect(screen.getByRole('status')).toHaveTextContent('aquecendo a conexão (80,5 Mbps, não entra na conta)')
    await act(async () => emitirProgresso({ segundo: 2, mbps: 640.2, bytes: 90_000_000, aquecendo: false }))
    expect(screen.getByRole('status')).toHaveTextContent('2 s · agora 640,2 Mbps · 90 MB usados')
    await act(async () => emitirProgresso({ segundo: 3, mbps: 'rápido' }))
    expect(screen.getByRole('status')).toHaveTextContent('2 s · agora 640,2 Mbps')
    expect(desligar).not.toHaveBeenCalled()
    await act(async () => responder(MEDIDO))
    expect(desligar).toHaveBeenCalledTimes(1)
    expect(screen.getByText('Concluído')).toBeInTheDocument()
  })

  it('o consentimento não fica guardado: um segundo teste abre o diálogo de novo', async () => {
    await abrir({ testar_download: MEDIDO })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    await clicar('Testar velocidade')
    expect(screen.getByRole('dialog')).toBeInTheDocument()
    expect(chamadasDe('testar_download')).toHaveLength(1)
  })

  it('rodando: mostra o estado, esconde os botões de iniciar e Cancelar interrompe e ignora a resposta tardia', async () => {
    let responder: (v: unknown) => void = () => {}
    const base = responderComando()
    invokeMock.mockImplementation(async (comando: string) =>
      comando === 'testar_download' ? new Promise(r => (responder = r)) : base(comando),
    )
    render(
      <ProvedorMetricas>
        <DetalheRede />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(0))
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByRole('status')).toHaveTextContent('Medindo download')
    expect(screen.getByRole('button', { name: 'Cancelar' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Testar ping' })).toBeNull()
    await clicar('Cancelar')
    expect(chamadasDe('cancelar_download')).toHaveLength(1)
    expect(desligar).toHaveBeenCalledTimes(1)
    expect(screen.getByRole('button', { name: 'Testar velocidade' })).toBeInTheDocument()
    await act(async () => responder(MEDIDO))
    expect(screen.queryByText('Concluído')).toBeNull()
  })

  it('Cloudflare indisponível: texto claro, sem termo técnico, e Tentar de novo volta ao consentimento', async () => {
    await abrir({ testar_download: { estado: 'indisponivel' } })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    const alerta = screen.getByRole('alert')
    expect(alerta).toHaveTextContent('Teste de velocidade indisponível')
    expect(alerta).toHaveTextContent('não respondeu ou limitou o teste')
    expect(alerta.textContent).not.toMatch(/HTTP|403|429|timeout/i)
    await clicar('Tentar a velocidade de novo')
    expect(within(screen.getByRole('dialog')).getByRole('button', { name: 'Continuar' })).toBeInTheDocument()
    expect(chamadasDe('testar_download')).toHaveLength(1)
  })

  it('recusa do Rust (erro) vira texto com o motivo', async () => {
    await abrir()
    invokeMock.mockImplementation(async (c: string) =>
      c === 'testar_download' ? Promise.reject('Já existe um teste de rede em andamento.') : responderComando()(c),
    )
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByRole('alert')).toHaveTextContent('Já existe um teste de rede em andamento.')
  })

  it('resposta em formato inesperado não vira número', async () => {
    await abrir({ testar_download: { estado: 'concluido', sustentada_mbps: 'rápido' } })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByRole('alert')).toHaveTextContent('formato inesperado')
  })
})
