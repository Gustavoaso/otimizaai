import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { responderComando } from '../../testes/respostas-tauri'
import { DetalheRede } from './DetalheRede'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const RESUMO = { mediana_ms: 18.4, jitter_ms: 3.2, perda_pct: 0, amostras: 10, respondidas: 10 }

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

describe('ping na tela de Rede (RN08a)', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('clicar abre o diálogo com destino, IP e custo, sem chamar o comando', async () => {
    await abrir()
    await clicar('Testar ping')
    const dialogo = screen.getByRole('dialog', { name: 'Testar o ping?' })
    expect(dialogo).toHaveTextContent('speed.cloudflare.com')
    expect(dialogo).toHaveTextContent('Seu endereço IP chega a esse servidor.')
    expect(dialogo).toHaveTextContent('menos de 10 KB')
    expect(chamadasDe('testar_ping')).toHaveLength(0)
  })

  it('Cancelar e Esc fecham o diálogo sem invocar o teste', async () => {
    await abrir({ testar_ping: { estado: 'concluido', resumo: RESUMO } })
    await clicar('Testar ping')
    await clicar('Cancelar')
    expect(screen.queryByRole('dialog')).toBeNull()
    await clicar('Testar ping')
    fireEvent.keyDown(document, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(chamadasDe('testar_ping')).toHaveLength(0)
  })

  it('Continuar invoca o teste com o aval e mostra mediana, jitter, perda e o rótulo', async () => {
    await abrir({ testar_ping: { estado: 'concluido', resumo: RESUMO } })
    await clicar('Testar ping')
    await clicar('Continuar')
    expect(chamadasDe('testar_ping')).toEqual([['testar_ping', { consentimento: true }]])
    // Cada número aparece na faixa de dados e no card do resultado
    expect(screen.getAllByText('18 ms', { selector: 'dd' })).toHaveLength(2)
    expect(screen.getAllByText('3,2 ms', { selector: 'dd' })).toHaveLength(2)
    expect(screen.getAllByText('0 %', { selector: 'dd' })).toHaveLength(2)
    expect(screen.getByText(/Latência TCP · 10 amostras · speed\.cloudflare\.com/)).toBeInTheDocument()
    expect(screen.getByText('Concluído')).toBeInTheDocument()
  })

  it('o consentimento não fica guardado: um segundo teste abre o diálogo de novo', async () => {
    await abrir({ testar_ping: { estado: 'concluido', resumo: RESUMO } })
    await clicar('Testar ping')
    await clicar('Continuar')
    await clicar('Testar ping')
    expect(screen.getByRole('dialog')).toBeInTheDocument()
    expect(chamadasDe('testar_ping')).toHaveLength(1)
  })

  it('rodando: mostra o estado em texto e Cancelar pede a interrupção e ignora a resposta tardia', async () => {
    let responder: (v: unknown) => void = () => {}
    const base = responderComando()
    invokeMock.mockImplementation(async (comando: string) =>
      comando === 'testar_ping' ? new Promise(r => (responder = r)) : base(comando),
    )
    render(
      <ProvedorMetricas>
        <DetalheRede />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(0))
    await clicar('Testar ping')
    await clicar('Continuar')
    expect(screen.getByRole('status')).toHaveTextContent('Testando ping')
    await clicar('Cancelar')
    expect(chamadasDe('cancelar_ping')).toHaveLength(1)
    expect(screen.getByRole('button', { name: 'Testar ping' })).toBeInTheDocument()
    await act(async () => responder({ estado: 'cancelado' }))
    expect(screen.queryByText('Concluído')).toBeNull()
  })

  it('sem resposta: explica (VPN, proxy, firewall) e Tentar de novo volta ao consentimento', async () => {
    await abrir({ testar_ping: { estado: 'sem_resposta', resumo: { ...RESUMO, mediana_ms: null, jitter_ms: null, perda_pct: 100, respondidas: 0 } } })
    await clicar('Testar ping')
    await clicar('Continuar')
    expect(screen.getByRole('alert')).toHaveTextContent(/VPN, proxy ou firewall/)
    await clicar('Tentar de novo')
    expect(within(screen.getByRole('dialog')).getByRole('button', { name: 'Continuar' })).toBeInTheDocument()
    expect(chamadasDe('testar_ping')).toHaveLength(1)
  })

  it('recusa do Rust (erro) vira texto com Tentar de novo', async () => {
    await abrir({ testar_ping: new Error('x') })
    await clicar('Testar ping')
    await clicar('Continuar')
    expect(screen.getByRole('alert')).toHaveTextContent('Não foi possível medir o ping.')
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeInTheDocument()
  })

  it('resposta em formato inesperado não vira resultado', async () => {
    await abrir({ testar_ping: { estado: 'concluido', resumo: { mediana_ms: null } } })
    await clicar('Testar ping')
    await clicar('Continuar')
    expect(screen.getByRole('alert')).toHaveTextContent('formato inesperado')
  })

  it('não promete mais o ping "para a Fase 2"', async () => {
    await abrir()
    expect(screen.queryByText(/Fase 2/)).toBeNull()
  })
})
