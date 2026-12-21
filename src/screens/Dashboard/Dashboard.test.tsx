import { act, cleanup, render, screen, within } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { ProvedorLimiares } from '../../hooks/ProvedorLimiares'
import { RESPOSTAS, responderComando } from '../../testes/respostas-tauri'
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
    expect(card('Rede')).toHaveTextContent('Escala0–500 Mbps')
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

// Card pelo rótulo; o primeiro "CPU"/"GPU" é o título do card (o outro está no card Temperatura)
function card(rotulo: string) {
  const el = screen.getAllByText(rotulo, { selector: 'span' })[0]?.parentElement?.parentElement?.parentElement
  if (!el) throw new Error(`card ${rotulo} não encontrado`)
  return el
}

const CARDS = ['CPU', 'GPU', 'RAM', 'Disco', 'Rede', 'Temperatura']
const COMANDOS = ['cpu', 'gpu', 'ram', 'disco', 'rede'].map((nome) => `get_metricas_${nome}`)
const semColeta = () => Object.fromEntries(COMANDOS.map((comando) => [comando, new Error('sem IPC')]))
const cpuCom = (temperatura_c: number | null) => ({ ...(RESPOSTAS['get_metricas_cpu'] as object), temperatura_c })
const gpuCom = (trocas: object) => ({ ...(RESPOSTAS['get_metricas_gpu'] as object), ...trocas })

describe('Dashboard: só mostra o que foi lido', () => {
  beforeEach(() => vi.useFakeTimers())

  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('CPU sem uso e sem temperatura fica sem leitura, nunca com o selo "Normal"', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), uso_total: null, uso_por_nucleo: [], temperatura_c: null }
    await abrir({ get_metricas_cpu: cpu })
    expect(card('CPU')).toHaveTextContent('Indisponível')
    expect(card('CPU')).not.toHaveTextContent('Normal')
  })

  it('antes da primeira leitura diz "carregando", sem número nem curva', () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(
      <ProvedorMetricas>
        <Dashboard />
      </ProvedorMetricas>,
    )
    for (const nome of CARDS) {
      expect(card(nome)).toHaveTextContent('CARREGANDO…')
      expect(card(nome).querySelector('polyline')).toBeNull()
      expect(within(card(nome)).getByText('Sem leitura')).toBeVisible()
    }
    expect(screen.getByRole('img', { name: 'Health Score: carregando' })).toHaveTextContent(/^SAÚDE$/)
    expect(screen.queryByText('Sistema saudável')).not.toBeInTheDocument()
  })

  it('com a coleta falhando diz "indisponível", sem score de reserva nem curva', async () => {
    await abrir(semColeta())
    for (const nome of CARDS) {
      expect(card(nome)).toHaveTextContent('INDISPONÍVEL')
      expect(card(nome).querySelector('polyline')).toBeNull()
    }
    expect(screen.getByRole('img', { name: 'Health Score: indisponível' })).toHaveTextContent(/^SAÚDE$/)
    expect(screen.getByText(/a coleta de métricas não respondeu/)).toBeInTheDocument()
  })

  it('cálculo do Health Score falhando não vira 85', async () => {
    await abrir({ calcular_health_score: new Error('sem IPC') })
    expect(screen.getByRole('img', { name: 'Health Score: indisponível' })).toHaveTextContent(/^SAÚDE$/)
    expect(screen.getByText(/o cálculo não respondeu/)).toBeInTheDocument()
  })

  it('sem nenhum disco, o Health Score fica indisponível', async () => {
    await abrir({ get_metricas_disco: [] })
    expect(card('Disco')).toHaveTextContent('INDISPONÍVEL')
    expect(screen.getByRole('img', { name: 'Health Score: indisponível' })).toBeInTheDocument()
    expect(screen.getByText(/a coleta não encontrou nenhum disco/)).toBeInTheDocument()
    expect(screen.queryByText(/não respondeu/)).not.toBeInTheDocument()
  })

  it('cada card escreve o estado, não só a cor', async () => {
    await abrir({ get_metricas_cpu: cpuCom(80) })
    const estados = CARDS.map((nome) => within(card(nome)).getByText(/^(Normal|Atenção|Crítico|Info|Sem leitura)$/).textContent)
    // CPU, GPU, RAM, Disco, Rede, Temperatura
    expect(estados).toEqual(['Atenção', 'Sem leitura', 'Atenção', 'Crítico', 'Info', 'Atenção'])
  })

  it('coleta que para de responder não deixa a última leitura como atual', async () => {
    await abrir()
    expect(card('CPU')).toHaveTextContent('55%')
    invokeMock.mockImplementation(responderComando(semColeta()))
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(card('CPU')).toHaveTextContent('INDISPONÍVEL')
    expect(card('CPU').querySelector('polyline')).toBeNull()
    expect(screen.getByRole('img', { name: 'Health Score: indisponível' })).toBeInTheDocument()
  })

  it('GPU sem uso: sem linha em zero', async () => {
    await abrir()
    expect(card('GPU')).toHaveTextContent('INDISPONÍVEL')
    expect(card('GPU').querySelector('polyline')).toBeNull()
  })

  it('Temperatura: usa a leitura real da CPU e diz que a GPU não tem', async () => {
    await abrir()
    expect(card('Temperatura')).toHaveTextContent('62 °C')
    expect(card('Temperatura')).toHaveTextContent('GPUIndisponível')
    expect(card('Temperatura')).not.toHaveTextContent('71 °C')
    expect(within(card('Temperatura')).getByText('Normal')).toBeVisible()
    // 62 °C numa escala 0–110
    expect(alturas('Temperatura')[0]).toBeCloseTo(60 - 62 * (60 / 110))
  })

  it('Temperatura: o destaque e o estado são os do componente mais quente', async () => {
    await abrir({ get_metricas_gpu: gpuCom({ temperatura_c: 88 }) })
    expect(card('Temperatura')).toHaveTextContent('88 °C')
    expect(card('Temperatura')).toHaveTextContent('CPU62 °C')
    expect(within(card('Temperatura')).getByText('Crítico')).toBeVisible()
    expect(alturas('Temperatura')[0]).toBeCloseTo(60 - 88 * (60 / 110))
  })

  it('Temperatura: sem sensor nenhum, sem número nem curva', async () => {
    await abrir({ get_metricas_cpu: cpuCom(null) })
    expect(card('Temperatura')).toHaveTextContent('INDISPONÍVEL')
    expect(card('Temperatura').querySelector('polyline')).toBeNull()
    expect(card('CPU')).toHaveTextContent('Temp.Indisponível')
  })

  it('CPU: o estado segue os limiares, não é "Normal" fixo', async () => {
    await abrir({ get_metricas_cpu: cpuCom(90) })
    expect(within(card('CPU')).getByText('Crítico')).toBeVisible()
  })
})

describe('Dashboard: limiares e buracos da coleta', () => {
  beforeEach(() => vi.useFakeTimers())

  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it.each([
    [74.9, 'Normal'],
    [75, 'Atenção'],
    [89.9, 'Atenção'],
    [90, 'Crítico'],
  ])('RAM com uso %s é "%s", como na tela de detalhe', async (uso_pct, estado) => {
    await abrir({ get_metricas_ram: { ...(RESPOSTAS['get_metricas_ram'] as object), uso_pct } })
    expect(within(card('RAM')).getByText(estado)).toBeVisible()
  })

  it('RAM e disco seguem os limites editados (RN18), não os padrões', async () => {
    const limiares = { cpuUso: 90, cpuTemperatura: 85, gpuTemperatura: 85, ramUso: 80, discoUso: 99 }
    invokeMock.mockImplementation(
      responderComando({
        get_limiares: limiares,
        get_metricas_ram: { ...(RESPOSTAS['get_metricas_ram'] as object), uso_pct: 85 },
      }),
    )
    render(
      <ProvedorLimiares>
        <ProvedorMetricas>
          <Dashboard />
        </ProvedorMetricas>
      </ProvedorLimiares>,
    )
    await act(() => vi.advanceTimersByTimeAsync(1000))
    // 85% era Atenção com o padrão (90%); com 80% é Crítico. O disco em 96% deixa de ser Crítico (99%)
    expect(within(card('RAM')).getByText('Crítico')).toBeVisible()
    expect(within(card('Disco')).getByText('Atenção')).toBeVisible()
  })

  const comGpu = { get_metricas_gpu: gpuCom({ uso_pct: 30 }) }
  const semDispositivo = { get_metricas_disco: [], get_metricas_rede: [] }

  // Duas leituras, uma coleta sem dado e mais duas leituras
  async function abrirComBuraco(buraco: Record<string, unknown>) {
    await abrir(comGpu)
    invokeMock.mockImplementation(responderComando(buraco))
    await act(() => vi.advanceTimersByTimeAsync(1000))
    invokeMock.mockImplementation(responderComando(comGpu))
    await act(() => vi.advanceTimersByTimeAsync(2000))
  }

  const trechos = (nome: string) =>
    [...card(nome).querySelectorAll('polyline')].map((linha) =>
      (linha.getAttribute('points') ?? '').split(' ').map((par) => Number(par.split(',')[0])),
    )

  it.each(CARDS)('%s: a curva é interrompida onde a coleta falhou', async (nome) => {
    await abrirComBuraco(semColeta())
    // 5 posições no eixo x (0 a 100); a do meio é a falha
    expect(trechos(nome)).toEqual([[0, 25], [75, 100]])
  })

  it.each(['Disco', 'Rede'])('%s: resposta sem nenhum dispositivo também interrompe a curva', async (nome) => {
    await abrirComBuraco(semDispositivo)
    expect(trechos(nome)).toEqual([[0, 25], [75, 100]])
  })
})
