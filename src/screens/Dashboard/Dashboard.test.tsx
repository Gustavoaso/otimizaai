import { act, cleanup, render, screen } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { responderComando } from '../../testes/respostas-tauri'
import { Dashboard } from './Dashboard'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

// Alturas (eixo y do SVG, 0 = topo) da linha do card
function alturas(rotulo: string) {
  const card = screen.getByText(rotulo, { selector: 'span' }).parentElement?.parentElement?.parentElement
  const pontos = card?.querySelector('polyline')?.getAttribute('points') ?? ''
  return pontos.split(' ').map((par) => Number(par.split(',')[1]))
}

async function abrir(trocas: Record<string, unknown> = {}) {
  invokeMock.mockImplementation(responderComando(trocas))
  render(
    <ProvedorMetricas>
      <Dashboard />
    </ProvedorMetricas>,
  )
  // Duas coletas: o gráfico precisa de pelo menos 2 pontos
  await act(() => vi.advanceTimersByTimeAsync(1000))
}

const rede = (down_bps: number) => [
  { interface: 'en0', down_bps, up_bps: 0, down_mb_total: 0, up_mb_total: 0 },
]

describe('Dashboard: escala dos gráficos dos cards', () => {
  beforeEach(() => vi.useFakeTimers())

  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('Rede: 400 Mbps fica dentro do gráfico, em escala 0–500', async () => {
    await abrir({ get_metricas_rede: rede(50_000_000) })
    expect(alturas('Rede')).toEqual([12, 12])
  })

  it('Rede: sem tráfego a linha fica na base', async () => {
    await abrir({ get_metricas_rede: rede(0) })
    expect(alturas('Rede')).toEqual([60, 60])
  })

  it('RAM: percentual continua na escala fixa 0–100', async () => {
    await abrir()
    expect(alturas('RAM')).toEqual([15, 15])
  })
})
