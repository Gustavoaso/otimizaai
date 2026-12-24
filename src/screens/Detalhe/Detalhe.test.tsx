import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { ProvedorLimiares } from '../../hooks/ProvedorLimiares'
import { RESPOSTAS, responderComando } from '../../testes/respostas-tauri'
import { DetalheCpu } from './DetalheCpu'
import { DetalheGpu } from './DetalheGpu'
import { DetalheRam } from './DetalheRam'
import { DetalheDisco } from './DetalheDisco'
import { DetalheRede } from './DetalheRede'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const AGORA = new Date('2026-01-01T12:00:00Z')
const SEGUNDOS = AGORA.getTime() / 1000
const PONTOS = [
  { timestamp: SEGUNDOS - 200, valor: 20 },
  { timestamp: SEGUNDOS - 100, valor: 80 },
]

async function abrir(tela: React.ReactElement, trocas: Record<string, unknown> = {}) {
  invokeMock.mockImplementation(responderComando(trocas))
  render(<ProvedorMetricas>{tela}</ProvedorMetricas>)
  await act(() => vi.advanceTimersByTimeAsync(0))
}

// Valor mostrado ao lado de um rótulo da faixa de dados
function dado(rotulo: string) {
  return screen.getAllByText(rotulo, { selector: 'dt' })[0]?.parentElement?.textContent
}

describe('telas de detalhe', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.setSystemTime(AGORA)
  })

  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.restoreAllMocks()
    vi.clearAllMocks()
  })

  it.each([DetalheCpu, DetalheGpu, DetalheRam, DetalheDisco, DetalheRede])(
    'mostra carregando enquanto a coleta não responde (%o)',
    async (Tela) => {
      invokeMock.mockImplementation(() => new Promise(() => {}))
      render(
        <ProvedorMetricas>
          <Tela />
        </ProvedorMetricas>,
      )
      expect(screen.getByRole('status')).toHaveTextContent('Carregando métricas')
    },
  )

  it.each([
    [DetalheCpu, 'cpu'],
    [DetalheGpu, 'gpu'],
    [DetalheRam, 'ram'],
    [DetalheDisco, 'disco'],
    [DetalheRede, 'rede'],
  ])('avisa quando a coleta falha (%o)', async (Tela, nome) => {
    await abrir(<Tela />, { [`get_metricas_${nome}`]: new Error('sem IPC') })
    expect(screen.getByRole('alert')).toHaveTextContent('Métricas indisponíveis')
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })

  it('CPU: mostra o que a coleta entrega e marca o resto como indisponível', async () => {
    await abrir(<DetalheCpu />)
    expect(dado('Uso')).toBe('Uso55%')
    expect(dado('Temperatura')).toBe('Temperatura62 °C')
    expect(dado('Frequência')).toBe('Frequência3,20 GHz')
    expect(dado('Núcleos / threads')).toBe('Núcleos / threads1 / 2')
    expect(dado('Base / máx.')).toBe('Base / máx.Indisponível')
    expect(screen.getByText('92%')).toBeInTheDocument()
    expect(screen.getByText('2 de 2 threads ativas')).toBeInTheDocument()
    expect(screen.getByText(/ainda não coleta o uso de CPU por processo/)).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('CPU: diz em texto o estado de cada núcleo, não só pela cor (RN13)', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), uso_por_nucleo: [40, 75, 90] }
    await abrir(<DetalheCpu />, { get_metricas_cpu: cpu })
    // A barra segmentada diz o estado no rótulo de leitor de tela; o texto visível é o percentual
    const threads = screen.getAllByRole('img', { name: /^T\d/ }).map((barra) => barra.getAttribute('aria-label'))
    expect(threads).toEqual(['T0: 40%, Normal', 'T1: 75%, Atenção', 'T2: 90%, Crítico'])
  })

  it('CPU: sem sensor de temperatura e sem frequência, não inventa valor', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), temperatura_c: null, frequencia_mhz: 0 }
    await abrir(<DetalheCpu />, { get_metricas_cpu: cpu })
    expect(dado('Temperatura')).toBe('TemperaturaIndisponível')
    expect(dado('Frequência')).toBe('FrequênciaIndisponível')
    expect(screen.getByText(/não informa a temperatura da CPU/)).toBeInTheDocument()
  })

  it('CPU: no Windows (sensor "Computer") a tela explica por que não há temperatura', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), temperatura_c: null, temperatura_motivo: 'sem_sensor_no_windows' }
    await abrir(<DetalheCpu />, { get_metricas_cpu: cpu })
    expect(screen.getByText(/o Windows não expõe a temperatura da CPU sem um driver de sensor/)).toBeInTheDocument()
  })

  it('GPU: mostra o motivo do uso e da temperatura ausentes', async () => {
    const gpu = {
      ...(RESPOSTAS['get_metricas_gpu'] as object),
      uso_motivo: 'contador_indisponivel',
      temperatura_motivo: 'sem_sensor_no_windows',
    }
    await abrir(<DetalheGpu />, { get_metricas_gpu: gpu })
    expect(screen.getByText(/não entregou o contador de uso da GPU/)).toBeInTheDocument()
    expect(screen.queryByText(/Detalhe técnico/)).not.toBeInTheDocument()
    expect(screen.getByText(/o Windows não expõe a temperatura da GPU/)).toBeInTheDocument()
  })

  it('CPU: sem leitura do uso mostra Indisponível com motivo e detalhe técnico, nunca 0%', async () => {
    const cpu = {
      ...(RESPOSTAS['get_metricas_cpu'] as object),
      uso_total: null,
      uso_por_nucleo: [],
      uso_motivo: 'contador_cpu_indisponivel',
      uso_detalhe_tecnico: 'consulta Processor: HRESULT Call failed with: 0x80041010',
      uso_fonte: 'wmi',
    }
    await abrir(<DetalheCpu />, { get_metricas_cpu: cpu })
    expect(dado('Uso')).toBe('UsoIndisponível')
    expect(screen.getAllByText(/nem pela leitura alternativa/).length).toBeGreaterThan(0)
    expect(screen.getByText(/Detalhe técnico: consulta Processor: HRESULT Call failed with: 0x80041010/)).toBeInTheDocument()
  })

  it('CPU: com a leitura alternativa (WMI) avisa a origem do uso', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), uso_fonte: 'wmi' }
    await abrir(<DetalheCpu />, { get_metricas_cpu: cpu })
    expect(dado('Uso')).toBe('Uso55%')
    expect(screen.getByText(/leitura alternativa do Windows \(WMI\)/)).toBeInTheDocument()
  })

  it('CPU: uso em estado de atenção diz o estado em texto e o cabeçalho tem janela e voltar', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), uso_total: 95 }
    const navegar = vi.fn()
    invokeMock.mockImplementation(responderComando({ get_metricas_cpu: cpu }))
    render(
      <ProvedorMetricas>
        <DetalheCpu onNavegar={navegar} />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(dado('Uso')).toBe('Uso95%Crítico')
    expect(screen.getByText('Coleta a cada 1 s')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '1 h' }))
    expect(screen.getByRole('button', { name: '1 h' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(screen.getByRole('button', { name: 'Voltar para a Visão Geral' }))
    expect(navegar).toHaveBeenCalledWith('visao-geral')
  })

  it('CPU: a partir de 85 °C mostra o alerta da RN03', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), temperatura_c: 85 }
    await abrir(<DetalheCpu />, { get_metricas_cpu: cpu })
    expect(screen.getByRole('alert')).toHaveTextContent('CPU em 85°C — acima do limite configurado de 85°C')
  })

  it('CPU: o alerta da RN03 usa o limite editado (RN18)', async () => {
    const cpu = { ...(RESPOSTAS['get_metricas_cpu'] as object), temperatura_c: 80 }
    const limiares = { cpuUso: 90, cpuTemperatura: 75, gpuTemperatura: 85, ramUso: 90, discoUso: 95 }
    invokeMock.mockImplementation(responderComando({ get_metricas_cpu: cpu, get_limiares: limiares }))
    render(
      <ProvedorLimiares>
        <ProvedorMetricas>
          <DetalheCpu />
        </ProvedorMetricas>
      </ProvedorLimiares>,
    )
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('alert')).toHaveTextContent('CPU em 80°C — acima do limite configurado de 75°C')
  })

  it('GPU: mostra o texto técnico do erro sob a frase do motivo', async () => {
    const gpu = {
      ...(RESPOSTAS['get_metricas_gpu'] as object),
      uso_motivo: 'contador_indisponivel',
      uso_detalhe_tecnico: 'consulta GPUEngine: HRESULT Call failed with: 0x80041010',
    }
    await abrir(<DetalheGpu />, { get_metricas_gpu: gpu })
    expect(screen.getByText('Detalhe técnico: consulta GPUEngine: HRESULT Call failed with: 0x80041010')).toBeInTheDocument()
  })

  it('GPU: sem dados do sistema, tudo indisponível', async () => {
    await abrir(<DetalheGpu />)
    expect(dado('Uso')).toBe('UsoIndisponível')
    expect(dado('VRAM total')).toBe('VRAM totalIndisponível')
    expect(screen.getByText(/não conseguiu ler o uso da GPU/)).toBeInTheDocument()
  })

  it('RAM: mostra uso, swap e estado em texto', async () => {
    await abrir(<DetalheRam />)
    expect(dado('Uso')).toBe('Uso75%Atenção')
    expect(dado('Usada')).toBe('Usada12.0 GB')
    expect(dado('Uso do swap')).toBe('Uso do swap25%')
    expect(dado('Cache')).toBe('CacheIndisponível')
  })

  it('Disco: lista os volumes com o estado em texto', async () => {
    await abrir(<DetalheDisco />)
    expect(screen.getByRole('cell', { name: 'disco-exemplo' })).toBeInTheDocument()
    expect(screen.getByRole('cell', { name: '96% · Crítico' })).toBeInTheDocument()
    expect(dado('S.M.A.R.T.')).toBe('S.M.A.R.T.Indisponível')
  })

  it('Disco: lista vazia é dita, sem valor inventado', async () => {
    await abrir(<DetalheDisco />, { get_metricas_disco: [] })
    expect(screen.getByText('Nenhum disco encontrado pelo sistema.')).toBeInTheDocument()
    expect(dado('Ocupação')).toBe('OcupaçãoIndisponível')
  })

  it('Rede: converte bytes/s em Mbps e não inventa ping', async () => {
    await abrir(<DetalheRede />)
    expect(dado('↓ Download')).toBe('↓ Download40.00 Mbps')
    expect(dado('↑ Upload')).toBe('↑ Upload2.00 Mbps')
    expect(screen.getByRole('cell', { name: '2.0 GB' })).toBeInTheDocument()
    expect(dado('Ping')).toBe('PingIndisponível')
  })

  it('gráfico: lê a janela de 5 min e diz quando não há histórico', async () => {
    await abrir(<DetalheRam />)
    expect(invokeMock).toHaveBeenCalledWith('get_historico', { tipo: 'ram_uso', ultimosSegundos: 300 })
    expect(screen.getByText(/Sem histórico ainda/)).toBeInTheDocument()
  })

  it('gráfico: diz quando o banco não pode ser lido', async () => {
    await abrir(<DetalheRam />, { get_historico: new Error('banco') })
    expect(screen.getByText(/Histórico indisponível/)).toBeInTheDocument()
  })

  it('gráfico: o erro devolvido pelo command (texto) não vira "sem histórico"', async () => {
    const responder = responderComando()
    invokeMock.mockImplementation(async (comando) => {
      // O Tauri rejeita com a String do Err do Rust, não com um Error
      if (comando === 'get_historico') return Promise.reject('no such table: metricas')
      return responder(comando)
    })
    render(
      <ProvedorMetricas>
        <DetalheRam />
      </ProvedorMetricas>,
    )
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByText(/Histórico indisponível/)).toBeInTheDocument()
    expect(screen.queryByText(/Sem histórico ainda/)).not.toBeInTheDocument()
  })

  it('gráfico: mostra pico, relê o banco e abre a dica no ponto mais próximo', async () => {
    await abrir(<DetalheRam />, { get_historico: PONTOS })
    expect(screen.getByText('pico 80% · escala 0–100%')).toBeInTheDocument()

    const area = screen.getByTestId('grafico-ram_uso')
    vi.spyOn(area, 'getBoundingClientRect').mockReturnValue({ left: 0, width: 300 } as DOMRect)
    fireEvent.mouseMove(area, { clientX: 100 }) // 1/3 da janela = ponto de 200 s atrás
    expect(screen.getByRole('tooltip')).toHaveTextContent('20%')
    fireEvent.mouseLeave(area)
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument()

    invokeMock.mockClear()
    await act(() => vi.advanceTimersByTimeAsync(5000))
    expect(invokeMock.mock.calls.filter(([c]) => c === 'get_historico')).toHaveLength(1)
  })
})
