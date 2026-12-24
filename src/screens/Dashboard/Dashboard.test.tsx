import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { ProvedorLimiares } from '../../hooks/ProvedorLimiares'
import { RESPOSTAS, responderComando } from '../../testes/respostas-tauri'
import { Dashboard } from './Dashboard'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

async function abrir(trocas: Record<string, unknown> = {}) {
  invokeMock.mockImplementation(responderComando(trocas))
  render(
    <ProvedorMetricas>
      <Dashboard />
    </ProvedorMetricas>,
  )
  // Duas coletas: a curva precisa de pelo menos 2 pontos
  await act(() => vi.advanceTimersByTimeAsync(1000))
}

// Linha da lista "Componentes" pelo nome
function linha(nome: string) {
  const lista = screen.getByRole('region', { name: 'Componentes' })
  // Sem leitura do disco a linha se chama só "Disco"
  const el = (within(lista).queryByText(nome) ?? within(lista).getByText(nome.replace(' /', ''))).closest('li')
  if (!el) throw new Error(`linha ${nome} não encontrada`)
  return el
}

const LINHAS = ['CPU', 'RAM', 'Disco /', 'Rede', 'GPU', 'Temperatura']
const COMANDOS = ['cpu', 'gpu', 'ram', 'disco', 'rede'].map((nome) => `get_metricas_${nome}`)
const semColeta = () => Object.fromEntries(COMANDOS.map((comando) => [comando, new Error('sem IPC')]))
const cpuCom = (temperatura_c: number | null) => ({ ...(RESPOSTAS['get_metricas_cpu'] as object), temperatura_c })
const gpuCom = (trocas: object) => ({ ...(RESPOSTAS['get_metricas_gpu'] as object), ...trocas })
const rede = (down_bps: number) => [{ interface: 'en0', down_bps, up_bps: 0, down_mb_total: 0, up_mb_total: 0 }]

const hooks = () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })
}

describe('Dashboard: cabeçalho', () => {
  hooks()

  it('mostra título, coleta a cada 1 s e o seletor de janela com 5 min escolhido', async () => {
    await abrir()
    expect(screen.getByRole('heading', { level: 1, name: 'Visão Geral' })).toBeInTheDocument()
    expect(screen.getByText('Coleta a cada 1 s')).toBeInTheDocument()
    const janela = within(screen.getByRole('group', { name: 'Janela do gráfico' })).getAllByRole('button')
    expect(janela.map((b) => b.textContent)).toEqual(['1 min', '5 min', '1 h', '24 h'])
    expect(janela.map((b) => b.getAttribute('aria-pressed'))).toEqual(['false', 'true', 'false', 'false'])
  })

  it('escolher 1 h troca a janela e a legenda do período anterior', async () => {
    await abrir()
    expect(screen.getByText('5 min antes')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '1 h' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('button', { name: '1 h' })).toHaveAttribute('aria-pressed', 'true')
    expect(screen.getByText('1 h antes')).toBeInTheDocument()
  })

  it('diz há quantos segundos foi a última leitura que respondeu', async () => {
    await abrir()
    expect(screen.getByText('Atualizado há 0 s')).toBeInTheDocument()
    invokeMock.mockImplementation(responderComando(semColeta()))
    await act(() => vi.advanceTimersByTimeAsync(3000))
    expect(screen.getByText('Atualizado há 3 s')).toBeInTheDocument()
    expect(screen.getByText('Coleta sem resposta')).toBeInTheDocument()
  })
})

describe('Dashboard: Health Score', () => {
  hooks()

  it('mostra a nota, o selo por extenso e a nota de cada componente com símbolo', async () => {
    await abrir({ calcular_health_score: { score: 82, status: 'Ok', cpu_score: 100, gpu_score: 100, ram_score: 50, disco_score: 100 }, get_metricas_gpu: gpuCom({ uso_pct: 10 }) })
    const cartao = screen.getByRole('region', { name: 'Health Score' })
    expect(cartao).toHaveTextContent('82/100')
    expect(within(cartao).getByText('Bom')).toBeVisible()
    expect(within(cartao).getByRole('img', { name: 'Health Score: 82 de 100' })).toBeInTheDocument()
    const nota = (rotulo: string) => within(cartao).getByText(rotulo)
    expect(nota('CPU')).toHaveTextContent('100')
    expect(within(nota('CPU')).getByRole('img', { name: 'bom' })).toBeInTheDocument()
    expect(nota('RAM')).toHaveTextContent('50')
    expect(within(nota('RAM')).getByRole('img', { name: 'atenção' })).toBeInTheDocument()
    expect(nota('GPU')).toHaveTextContent('100')
  })

  it.each([
    [79, 'Atenção'],
    [49, 'Crítico'],
  ])('nota %s tem o selo "%s"', async (score, selo) => {
    await abrir({ calcular_health_score: { score, status: score >= 50 ? 'Warn' : 'Crit', cpu_score: 0, gpu_score: 0, ram_score: 0, disco_score: 0 } })
    expect(within(screen.getByRole('region', { name: 'Health Score' })).getByText(selo)).toBeVisible()
  })

  it('GPU sem leitura e Rede aparecem como n/d, sem nota inventada', async () => {
    await abrir()
    const cartao = screen.getByRole('region', { name: 'Health Score' })
    expect(within(cartao).getByText('GPU')).toHaveTextContent('n/d')
    expect(within(cartao).getByText('Rede')).toHaveTextContent('n/d')
  })

  it('antes da primeira leitura diz "carregando", sem número nem score de reserva', () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(
      <ProvedorMetricas>
        <Dashboard />
      </ProvedorMetricas>,
    )
    const cartao = screen.getByRole('region', { name: 'Health Score' })
    expect(cartao).toHaveTextContent('Carregando…')
    expect(within(cartao).getByRole('img', { name: 'Health Score: carregando…' })).toBeInTheDocument()
    expect(cartao).toHaveTextContent('—/100')
    for (const nome of LINHAS) {
      expect(linha(nome)).toHaveTextContent('Carregando…')
      expect(linha(nome).querySelector('svg[preserveAspectRatio] path')).toBeNull()
    }
  })

  it('com a coleta falhando diz "indisponível" e a causa (RN14), sem curva', async () => {
    await abrir(semColeta())
    expect(screen.getByText(/a coleta de métricas não respondeu/)).toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Health Score' })).toHaveTextContent('Indisponível')
    for (const nome of LINHAS) {
      expect(linha(nome)).toHaveTextContent('Indisponível')
      expect(linha(nome).querySelector('svg[preserveAspectRatio] path')).toBeNull()
    }
  })

  it('cálculo do Health Score falhando não vira 85', async () => {
    await abrir({ calcular_health_score: new Error('sem IPC') })
    expect(screen.getByText(/o cálculo não respondeu/)).toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'Health Score' })).toHaveTextContent('—/100')
  })

  it('sem nenhum disco, o Health Score fica indisponível', async () => {
    await abrir({ get_metricas_disco: [] })
    expect(linha('Disco')).toHaveTextContent('Indisponível')
    expect(screen.getByText(/a coleta não encontrou nenhum disco/)).toBeInTheDocument()
    expect(screen.queryByText(/não respondeu/)).not.toBeInTheDocument()
  })

  it('coleta que para de responder não deixa a última leitura como atual', async () => {
    await abrir()
    expect(linha('CPU')).toHaveTextContent('55%')
    invokeMock.mockImplementation(responderComando(semColeta()))
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(linha('CPU')).toHaveTextContent('Indisponível')
    expect(screen.getByRole('region', { name: 'Health Score' })).toHaveTextContent('—/100')
  })
})

describe('Dashboard: lista Componentes', () => {
  hooks()

  it('lista os seis componentes e conta quantos são monitorados', async () => {
    await abrir()
    expect(screen.getByRole('region', { name: 'Componentes' })).toHaveTextContent('6 monitorados')
    expect(screen.getAllByRole('listitem')).toHaveLength(6)
  })

  it('mostra a nota contínua de cada componente, não só 0, 50 ou 100', async () => {
    await abrir({ calcular_health_score: { score: 79, status: 'Warn', cpu_score: 97, gpu_score: 100, ram_score: 25, disco_score: 63 }, get_metricas_gpu: gpuCom({ uso_pct: 10 }) })
    const cartao = screen.getByRole('region', { name: 'Health Score' })
    expect(within(cartao).getByText('CPU')).toHaveTextContent('97')
    expect(within(cartao).getByText('RAM')).toHaveTextContent('25')
    expect(within(within(cartao).getByText('RAM')).getByRole('img', { name: 'crítico' })).toBeInTheDocument()
    expect(within(cartao).getByText('Disco')).toHaveTextContent('63')
    expect(within(within(cartao).getByText('Disco')).getByRole('img', { name: 'atenção' })).toBeInTheDocument()
  })

  it('Disco mostra a vazão de leitura como no mockup R2 e, sem leitura, a capacidade (RN14g)', async () => {
    const disco = (leitura_mb_s: number | null) => [{ ...(RESPOSTAS['get_metricas_disco'] as object[])[0], leitura_mb_s, escrita_mb_s: leitura_mb_s === null ? null : 3 }]
    await abrir({ get_metricas_disco: disco(23.6) })
    expect(linha('Disco /')).toHaveTextContent('24 MB/s ler')
    expect(linha('Disco /')).not.toHaveTextContent('480 / 500 GB')
    cleanup()
    await abrir({ get_metricas_disco: disco(null) })
    expect(linha('Disco /')).toHaveTextContent('SSD · 480 / 500 GB')
    expect(linha('Disco /')).not.toHaveTextContent('MB/s')
  })

  it('cada linha escreve o estado, não só a cor', async () => {
    await abrir({ get_metricas_cpu: cpuCom(80) })
    const estado = (nome: string) => within(linha(nome)).getAllByText(/^(Normal|Atenção|Crítico|Ocioso|Indisponível|Carregando…)$/)[0]?.textContent
    // CPU 80 °C (Atenção), RAM 75% (Atenção), disco 96% (Crítico), rede ativa, GPU e Temperatura
    expect([estado('CPU'), estado('RAM'), estado('Disco /'), estado('Rede'), estado('GPU'), estado('Temperatura')]).toEqual([
      'Atenção',
      'Atenção',
      'Crítico',
      'Normal',
      'Indisponível',
      'Atenção',
    ])
  })

  it('CPU sem uso e sem temperatura fica sem leitura, nunca com o selo "Normal"', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), uso_total: null, uso_por_nucleo: [], temperatura_c: null }
    await abrir({ get_metricas_cpu: cpu })
    expect(linha('CPU')).toHaveTextContent('Indisponível')
    expect(linha('CPU')).not.toHaveTextContent('Normal')
  })

  it('mostra o detalhe real de cada componente', async () => {
    await abrir({ get_metricas_rede: rede(5_000_000) })
    expect(linha('CPU')).toHaveTextContent('3,2 GHz · 2 threads')
    expect(linha('RAM')).toHaveTextContent('12,0 / 16,0 GB')
    expect(linha('RAM')).toHaveTextContent('75%')
    expect(linha('Disco /')).toHaveTextContent('SSD · 480 / 500 GB')
    expect(linha('Rede')).toHaveTextContent('en0 · ↑ 0,0 Mbps')
    expect(linha('Rede')).toHaveTextContent('40,0Mbps')
  })

  it('GPU e Temperatura sem leitura ganham ícone tracejado, motivo curto e "Sem leitura"', async () => {
    const gpu = gpuCom({ uso_motivo: 'Driver não responde' })
    await abrir({ get_metricas_gpu: gpu, get_metricas_cpu: { ...(cpuCom(null) as object), temperatura_motivo: 'Exige administrador' } })
    expect(linha('GPU')).toHaveTextContent('Driver não responde')
    expect(within(linha('GPU')).getByText('Sem leitura')).toBeVisible()
    expect(linha('Temperatura')).toHaveTextContent('Exige administrador')
    expect(within(linha('Temperatura')).getByText('Sem leitura')).toBeVisible()
  })

  it('Temperatura: o motivo "sem_sensor_no_windows" do Rust aparece como "Exige administrador"', async () => {
    await abrir({ get_metricas_cpu: { ...(cpuCom(null) as object), temperatura_motivo: 'sem_sensor_no_windows' } })
    expect(linha('Temperatura')).toHaveTextContent('Exige administrador')
  })

  it('Temperatura: usa a leitura real da CPU', async () => {
    await abrir()
    expect(linha('Temperatura')).toHaveTextContent('62°C')
    expect(linha('Temperatura')).toHaveTextContent('CPU 62 °C')
    expect(within(linha('Temperatura')).getByText('Normal')).toBeVisible()
  })

  it('Temperatura: o destaque e o estado são os do componente mais quente', async () => {
    await abrir({ get_metricas_gpu: gpuCom({ temperatura_c: 88, uso_pct: 20 }) })
    expect(linha('Temperatura')).toHaveTextContent('88°C')
    expect(linha('Temperatura')).toHaveTextContent('CPU 62 °C · GPU 88 °C')
    expect(within(linha('Temperatura')).getByText('Crítico')).toBeVisible()
  })

  it('CPU: o estado segue os limiares, não é "Normal" fixo', async () => {
    await abrir({ get_metricas_cpu: cpuCom(90) })
    expect(within(linha('CPU')).getByText('Crítico')).toBeVisible()
  })

  it('rede parada é "Ocioso", com símbolo de menos', async () => {
    await abrir({ get_metricas_rede: rede(0) })
    expect(within(linha('Rede')).getByText('Ocioso')).toBeVisible()
  })

  it.each([
    [74.9, 'Normal'],
    [75, 'Atenção'],
    [89.9, 'Atenção'],
    [90, 'Crítico'],
  ])('RAM com uso %s é "%s", como na tela de detalhe', async (uso_pct, estado) => {
    await abrir({ get_metricas_ram: { ...(RESPOSTAS['get_metricas_ram'] as object), uso_pct } })
    expect(within(linha('RAM')).getByText(estado)).toBeVisible()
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
    expect(within(linha('RAM')).getByText('Crítico')).toBeVisible()
    expect(within(linha('Disco /')).getByText('Atenção')).toBeVisible()
  })
})

describe('Dashboard: curvas interrompidas onde a coleta falhou', () => {
  hooks()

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

  // O minigráfico tem a área e a linha; cada trecho contínuo começa com "M"
  const trechos = (nome: string) => ((linha(nome).querySelectorAll('svg[preserveAspectRatio] path')[1]?.getAttribute('d') ?? '').match(/M/g) ?? []).length

  it.each(LINHAS)('%s: a curva é interrompida onde a coleta falhou', async (nome) => {
    await abrirComBuraco(semColeta())
    expect(trechos(nome)).toBe(2)
  })

  it.each(['Disco /', 'Rede'])('%s: resposta sem nenhum dispositivo também interrompe a curva', async (nome) => {
    await abrirComBuraco(semDispositivo)
    expect(trechos(nome)).toBe(2)
  })
})

describe('Dashboard: gráfico', () => {
  hooks()

  const AGORA = new Date(2026, 0, 1, 12, 0, 0)

  // Histórico fictício: 10 min, 1 por segundo; o período anterior fica em 20% e o atual alterna 30% e 50%, com um pico de 80%
  function historico(tipo: string, segundos: number) {
    const fim = Math.floor(Date.now() / 1000)
    return Array.from({ length: segundos }, (_, i) => {
      const timestamp = fim - segundos + 1 + i
      const atual = timestamp > fim - 300
      const valor = !atual ? 20 : timestamp === fim - 100 ? 80 : i % 2 === 0 ? 30 : 50
      return { timestamp, valor: tipo === 'cpu_uso' ? valor : 5 }
    })
  }

  async function abrirComHistorico(horas: unknown[] = []) {
    vi.setSystemTime(AGORA)
    const base = responderComando()
    invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
      const { tipo, ultimosSegundos } = (args ?? {}) as { tipo: string; ultimosSegundos: number }
      if (comando === 'get_historico') return historico(tipo, ultimosSegundos)
      if (comando === 'get_historico_horas') return horas
      return base(comando)
    })
    render(
      <ProvedorMetricas>
        <Dashboard />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(1000))
  }

  it('tem as abas CPU, RAM, Disco e Rede e troca o valor grande ao escolher uma', async () => {
    await abrirComHistorico()
    const abas = within(screen.getByRole('tablist', { name: 'Componente do gráfico' })).getAllByRole('tab')
    expect(abas.map((a) => a.textContent)).toEqual(['CPU', 'RAM', 'Disco', 'Rede'])
    expect(abas.map((a) => a.getAttribute('aria-selected'))).toEqual(['true', 'false', 'false', 'false'])
    expect(screen.getByRole('tabpanel', { name: 'CPU, 5 min' })).toHaveTextContent('55%')
    expect(screen.getByRole('tabpanel')).toHaveTextContent('3,2 GHz · 2 threads ativas')

    fireEvent.click(screen.getByRole('tab', { name: 'RAM' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('tab', { name: 'RAM' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('tabpanel', { name: 'RAM, 5 min' })).toHaveTextContent('75%')
    expect(screen.getByRole('tabpanel')).toHaveTextContent('12,0 / 16,0 GB')
  })

  it('mostra média, pico, mínimo e a hora do pico da janela, e a linha do período anterior', async () => {
    await abrirComHistorico()
    const painel = screen.getByRole('tabpanel')
    // 299 pontos alternando 30/50 e um pico de 80 (o ponto atual mais antigo, i = 300, fica fora do alterna)
    expect(within(painel).getByText('Pico')).toHaveTextContent('80%')
    expect(within(painel).getByText('Mínimo')).toHaveTextContent('30%')
    const media = within(painel).getByText('Média')?.textContent ?? ''
    expect(Number(media.replace('Média', '').replace('%', ''))).toBeGreaterThanOrEqual(39)
    const picoEm = new Date((Math.floor(AGORA.getTime() / 1000) + 1 - 100) * 1000).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', hour12: false })
    expect(within(painel).getByText('Pico às')).toHaveTextContent(picoEm)
    expect(within(painel).getByText('5 min antes')).toBeInTheDocument()
    expect(painel.querySelectorAll('svg path')).toHaveLength(3) // período anterior, área e linha
    expect(within(painel).getByText('100%')).toBeInTheDocument()
    expect(within(painel).getByText('-5:00')).toBeInTheDocument()
  })

  it('o resumo do gráfico está disponível por texto para leitor de tela', async () => {
    await abrirComHistorico()
    expect(screen.getByRole('img', { name: /CPU, 5 min: média \d+%, pico 80%/ })).toBeInTheDocument()
  })

  it('sem histórico gravado diz o que fazer, sem desenhar linha', async () => {
    invokeMock.mockImplementation(responderComando())
    render(
      <ProvedorMetricas>
        <Dashboard />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(1000))
    const painel = screen.getByRole('tabpanel')
    expect(painel).toHaveTextContent('Sem histórico ainda: aguarde alguns segundos de coleta.')
    expect(painel.querySelector('svg')).toBeNull()
    expect(within(painel).getByText('Média')).toHaveTextContent('—')
  })

  it('banco com falha diz "indisponível", com causa e ação (RN14)', async () => {
    invokeMock.mockImplementation(responderComando({ get_historico: new Error('banco') }))
    render(
      <ProvedorMetricas>
        <Dashboard />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(screen.getByRole('tabpanel')).toHaveTextContent('Histórico indisponível: não foi possível ler o banco local. Feche e abra o app.')
  })

  it('24 h usa o resumo por hora: mínimo do banco e sem período anterior', async () => {
    const hora = Math.floor(AGORA.getTime() / 1000 / 3600) * 3600
    await abrirComHistorico([
      { hora: hora - 7200, media: 20, minimo: 7, maximo: 40, amostras: 3600, incompleta: false },
      { hora: hora - 3600, media: 60, minimo: 30, maximo: 90, amostras: 3600, incompleta: false },
      { hora, media: 10, minimo: 4, maximo: 15, amostras: 1200, incompleta: false },
    ])
    fireEvent.click(screen.getByRole('button', { name: '24 h' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    const painel = screen.getByRole('tabpanel', { name: 'CPU, 24 h' })
    expect(within(painel).getByText('Média')).toHaveTextContent('36%') // (20 * 3600 + 60 * 3600 + 10 * 1200) / 8400
    expect(within(painel).getByText('Pico')).toHaveTextContent('90%')
    expect(within(painel).getByText('Mínimo')).toHaveTextContent('4%')
    expect(within(painel).getByText('Pico às')).toHaveTextContent(`${String(new Date((hora - 3600) * 1000).getHours()).padStart(2, '0')}h`)
    expect(within(painel).queryByText(/antes/)).not.toBeInTheDocument()
    expect(within(painel).getByText('-24 h')).toBeInTheDocument()
  })

  it('Rede: a escala do eixo acompanha o maior valor, em Mbps', async () => {
    await abrirComHistorico()
    // o histórico fictício de rede é 5 em todos os pontos: escala 0 a 5
    fireEvent.click(screen.getByRole('tab', { name: 'Rede' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(within(screen.getByRole('tabpanel')).getByText('5 Mbps')).toBeInTheDocument()
  })
})
