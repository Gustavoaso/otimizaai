import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { responderComando } from '../../testes/respostas-tauri'
import { DetalheRede } from './DetalheRede'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
// Valores fictícios
const MEDIDO = { estado: 'concluido', mbps: 287.63, bytes: 61_400_000, segundos: 1.7, acima_de: false }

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

describe('speed test de download na tela de Rede (RN08a, D-061)', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('clicar abre o diálogo com destino, IP e custo até 100 MB, sem chamar o comando', async () => {
    await abrir()
    await clicar('Testar velocidade')
    const dialogo = screen.getByRole('dialog', { name: 'Testar a velocidade?' })
    expect(dialogo).toHaveTextContent('speed.cloudflare.com')
    expect(dialogo).toHaveTextContent('Seu endereço IP chega a esse servidor.')
    expect(dialogo).toHaveTextContent('até 100 MB')
    expect(dialogo).toHaveTextContent('até 15 s')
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

  it('Continuar invoca o teste só com o aval e mostra Mbps, tempo e MB usados', async () => {
    await abrir({ testar_download: MEDIDO })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(chamadasDe('testar_download')).toEqual([['testar_download', { consentimento: true }]])
    expect(screen.getByText('287,6 Mbps', { selector: 'dd' })).toBeInTheDocument()
    expect(screen.getByText(/Download medido em 1,7 s · usou 61 MB · speed\.cloudflare\.com/)).toBeInTheDocument()
    expect(screen.getByText('Concluído')).toBeInTheDocument()
    expect(screen.queryByText(/acima de/)).toBeNull()
  })

  it('chegou ao teto de bytes: mostra "acima de X Mbps"', async () => {
    await abrir({ testar_download: { ...MEDIDO, mbps: 940.2, bytes: 99_999_999, segundos: 0.8, acima_de: true } })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByText('acima de 940,2 Mbps', { selector: 'dd' })).toBeInTheDocument()
    expect(screen.getByText(/usou 100 MB/)).toBeInTheDocument()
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
    expect(screen.queryByRole('button', { name: 'Testar ping' })).toBeNull()
    await clicar('Cancelar')
    expect(chamadasDe('cancelar_download')).toHaveLength(1)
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
    await abrir({ testar_download: { estado: 'concluido', mbps: 'rápido' } })
    await clicar('Testar velocidade')
    await clicar('Continuar')
    expect(screen.getByRole('alert')).toHaveTextContent('formato inesperado')
  })
})
