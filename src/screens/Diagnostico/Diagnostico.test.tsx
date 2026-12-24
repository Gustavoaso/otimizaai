import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { ProvedorLimiares } from '../../hooks/ProvedorLimiares'
import { RESPOSTAS } from '../../testes/respostas-tauri'
import { Diagnostico } from './Diagnostico'
import { analisar } from '../../hooks/diagnostico'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('../../hooks/diagnostico', async (importOriginal) => {
  const real = await importOriginal<typeof import('../../hooks/diagnostico')>()
  return { ...real, analisar: vi.fn(real.analisar) }
})

const invokeMock = vi.mocked(invoke)

const serie = (valor: number, segundos: number) =>
  Array.from({ length: segundos }, (_, i) => ({ timestamp: i, valor }))

const DISCO_FOLGADO = [{ nome: 'disco-exemplo', ponto_montagem: '/', usado_gb: 300, total_gb: 500, uso_pct: 60, tipo: 'SSD', saude: 'Ok' }]
const GRUPOS = [
  ['Navegador exemplo', 3_200_000_000],
  ['Editor exemplo', 1_500_000_000],
  ['Chat exemplo', 900_000_000],
  ['Utilitário exemplo', 100_000_000],
].map(([nome, bytes]) => ({ nome, nome_exibicao: nome, exe: null, pids: [1], processos: 1, bytes, protegido: null }))

const INICIO_DIA = new Date(2026, 0, 1, 0, 0, 0).getTime() / 1000
// Uma hora por média, a partir de 00:00 local; `incompleta` marca índices
const horasDe = (medias: number[], incompletas: number[] = []) =>
  medias.map((media, i) => ({ hora: INICIO_DIA + i * 3600, media, minimo: media - 5, maximo: media + 5, amostras: 3600, incompleta: incompletas.includes(i) }))

interface Cenario {
  historico?: Record<string, ReturnType<typeof serie>>
  comandos?: Record<string, unknown>
  horas?: Record<string, ReturnType<typeof horasDe>>
}

// Respostas padrão: tudo calmo; cada teste troca só o que importa
function preparar({ historico = {}, comandos = {}, horas = {} }: Cenario = {}) {
  const padrao = {
    ...RESPOSTAS,
    get_metricas_disco: DISCO_FOLGADO,
    get_metricas_ram: { usada_mb: 8192, total_mb: 16384, uso_pct: 50, swap_usada_mb: 0, swap_total_mb: 2048, swap_uso_pct: 0 },
    get_consumidores_ram: { gerado_em: 0, livre_bytes: 0, total_bytes: 0, elegiveis: 4, grupos: GRUPOS },
    ...comandos,
  } as Record<string, unknown>
  const series: Record<string, ReturnType<typeof serie>> = {
    cpu_uso: serie(30, 300),
    cpu_temp: serie(55, 300),
    ram_uso: serie(50, 300),
    ...historico,
  }
  invokeMock.mockImplementation((async (comando: string, args?: Record<string, unknown>) => {
    if (comando === 'get_historico') return series[String(args?.tipo)] ?? []
    if (comando === 'get_historico_horas') return horas[String(args?.tipo)] ?? []
    const resposta = padrao[comando]
    if (resposta instanceof Error) throw resposta
    return resposta
  }) as typeof invoke)
}

async function abrir(onNavegar = vi.fn()) {
  render(
    <ProvedorLimiares>
      <ProvedorMetricas>
        <Diagnostico onNavegar={onNavegar} />
      </ProvedorMetricas>
    </ProvedorLimiares>,
  )
  await act(() => vi.advanceTimersByTimeAsync(1200))
  return onNavegar
}

describe('Diagnóstico', () => {
  // Relógio fixo em 01/01/2026 12:30 local: as horas dos testes (00:00 a 11:00) são cheias e estão na janela de 24 h
  beforeEach(() => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date(2026, 0, 1, 12, 30, 0))
  })
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('tudo calmo: mostra "Tudo certo" com o que foi verificado e zera os contadores', async () => {
    preparar()
    await abrir()
    expect(screen.getByRole('heading', { name: 'Tudo certo' })).toBeInTheDocument()
    expect(screen.getByText(/Nenhum achado Crítico ou de Atenção nos últimos 5 min/)).toBeInTheDocument()
    expect(screen.getByText(/Maiores valores da janela: CPU 30%, RAM 50%, disco 60%, CPU a 55 °C/)).toBeInTheDocument()
    const resumo = screen.getByRole('list', { name: 'Resumo dos achados' })
    expect(within(resumo).getAllByText('0')).toHaveLength(3)
  })

  it('sem sensor de temperatura: "Tudo certo" não diz que a temperatura foi verificada', async () => {
    preparar({ historico: { cpu_temp: [] } })
    await abrir()
    expect(screen.getByRole('heading', { name: 'Tudo certo' })).toBeInTheDocument()
    expect(screen.getByText(/Verificados: RAM, CPU, disco e a coleta\./)).toBeInTheDocument()
    expect(screen.queryByText(/Verificados:.*temperatura/)).not.toBeInTheDocument()
  })

  it('a análise roda só no tick de 60 s, não a cada segundo', async () => {
    preparar()
    await abrir()
    const antes = vi.mocked(analisar).mock.calls.length
    await act(() => vi.advanceTimersByTimeAsync(30_000))
    expect(vi.mocked(analisar).mock.calls.length).toBe(antes)
    await act(() => vi.advanceTimersByTimeAsync(31_000))
    expect(vi.mocked(analisar).mock.calls.length).toBeGreaterThan(antes)
    expect(vi.mocked(analisar).mock.calls.length).toBeLessThanOrEqual(antes + 2)
  })

  it('com achados: conta por gravidade, abre só o mais grave e expande os outros ao clicar', async () => {
    preparar({
      historico: { ram_uso: serie(92, 300), cpu_uso: serie(80, 300) },
      comandos: { get_metricas_disco: [{ ...DISCO_FOLGADO[0], uso_pct: 92, usado_gb: 460 }] },
    })
    await abrir()

    const resumo = screen.getByRole('list', { name: 'Resumo dos achados' })
    expect(within(resumo).getByText('Crítico').previousSibling).toHaveTextContent('1')
    expect(within(resumo).getByText('Atenção').previousSibling).toHaveTextContent('2')
    expect(within(resumo).getByText('Info').previousSibling).toHaveTextContent('0')

    const ram = screen.getByRole('button', { name: /RAM pressionada/ })
    const cpu = screen.getByRole('button', { name: /CPU alta de forma sustentada/ })
    expect(ram).toHaveAttribute('aria-expanded', 'true')
    expect(cpu).toHaveAttribute('aria-expanded', 'false')
    expect(screen.queryByText(/não mede o uso de CPU por programa/)).not.toBeInTheDocument()

    fireEvent.click(cpu)
    expect(cpu).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByText(/não mede o uso de CPU por programa/)).toBeInTheDocument()
    expect(screen.getByText(/Uso médio da CPU: 80%/)).toBeInTheDocument()
  })

  it('achado de RAM: causa marcada como hipótese e 3 maiores consumidores', async () => {
    preparar({ historico: { ram_uso: serie(92, 300) } })
    await abrir()
    expect(screen.getByText('hipótese')).toBeInTheDocument()
    expect(screen.getByText(/Uso médio de RAM: 92%/)).toBeInTheDocument()
    expect(screen.getByText('Maiores consumidores de memória')).toBeInTheDocument()
    expect(screen.getByText('Navegador exemplo')).toBeInTheDocument()
    expect(screen.getByText('3,2 GB')).toBeInTheDocument()
    expect(screen.getByText('Chat exemplo')).toBeInTheDocument()
    expect(screen.queryByText('Utilitário exemplo')).not.toBeInTheDocument()
  })

  it('o botão da recomendação abre a tela existente', async () => {
    preparar({ historico: { ram_uso: serie(92, 300) } })
    const onNavegar = await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Abrir Liberar RAM/ }))
    expect(onNavegar).toHaveBeenCalledWith('liberar-ram')
  })

  it('disco quase cheio recomenda a Limpeza', async () => {
    preparar({ comandos: { get_metricas_disco: [{ ...DISCO_FOLGADO[0], uso_pct: 93, usado_gb: 465 }] } })
    const onNavegar = await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Abrir Limpeza de disco/ }))
    expect(onNavegar).toHaveBeenCalledWith('limpeza')
  })

  it('sem dados suficientes: diz quanto há e quanto falta, com barra de progresso', async () => {
    preparar({ historico: { cpu_uso: serie(30, 60), ram_uso: serie(50, 60), cpu_temp: serie(55, 60) } })
    await abrir()
    expect(screen.getByRole('heading', { name: 'Coletando dados' })).toBeInTheDocument()
    expect(screen.getByText(/Há 59 s; faltam 4 min/)).toBeInTheDocument()
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '22')
    expect(screen.queryByRole('heading', { name: 'Tudo certo' })).not.toBeInTheDocument()
  })

  it('coleta parada: um achado Crítico e os demais pausados', async () => {
    preparar({
      historico: { ram_uso: serie(92, 300) },
      comandos: { get_metricas_cpu: new Error('coleta parada') },
    })
    await abrir()
    expect(screen.getByRole('button', { name: /Coleta parada/ })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Demais achados pausados' })).toBeInTheDocument()
    expect(screen.queryByText(/RAM pressionada/)).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Tudo certo' })).not.toBeInTheDocument()
  })

  it('janela: 60 min refaz a consulta com 3600 s', async () => {
    preparar()
    await abrir()
    expect(screen.getByRole('button', { name: '5 min' })).toHaveAttribute('aria-pressed', 'true')

    invokeMock.mockClear()
    fireEvent.click(screen.getByRole('button', { name: '60 min' }))
    await act(() => vi.advanceTimersByTimeAsync(100))
    expect(screen.getByRole('button', { name: '60 min' })).toHaveAttribute('aria-pressed', 'true')
    expect(invokeMock).toHaveBeenCalledWith('get_historico', { tipo: 'ram_uso', ultimosSegundos: 3600 })
  })

  describe('janela de 24 h', () => {
    const COMPLETO = [20, 20, 20, 85, 20, 20]

    async function abrir24h(cenario: Cenario) {
      preparar(cenario)
      const onNavegar = await abrir()
      invokeMock.mockClear()
      fireEvent.click(screen.getByRole('button', { name: '24 h' }))
      await act(() => vi.advanceTimersByTimeAsync(200))
      return onNavegar
    }

    it('fica habilitada, sem aviso de etapa futura, e lê só cpu_uso e ram_uso por hora, uma de cada vez', async () => {
      preparar()
      await abrir()
      const botao = screen.getByRole('button', { name: '24 h' })
      expect(botao).toBeEnabled()
      expect(screen.queryByText(/próxima etapa/)).not.toBeInTheDocument()

      invokeMock.mockClear()
      fireEvent.click(botao)
      await act(() => vi.advanceTimersByTimeAsync(200))
      expect(botao).toHaveAttribute('aria-pressed', 'true')
      const horasChamadas = invokeMock.mock.calls.filter(([c]) => c === 'get_historico_horas')
      expect(horasChamadas.map(([, a]) => a)).toEqual([{ tipo: 'cpu_uso' }, { tipo: 'ram_uso' }])
      // não traz as ~86 mil linhas por tipo da leitura simples
      expect(invokeMock.mock.calls.some(([c, a]) => c === 'get_historico' && (a as { ultimosSegundos: number }).ultimosSegundos === 86_400)).toBe(false)
    })

    it('a leitura seguinte não começa antes de a anterior terminar (sem sobrepor)', async () => {
      preparar()
      await abrir()
      let emAndamento = 0
      let maximoSimultaneo = 0
      invokeMock.mockImplementation((async (comando: string) => {
        if (comando !== 'get_historico_horas') return comando === 'get_historico' ? [] : (RESPOSTAS as Record<string, unknown>)[comando]
        emAndamento += 1
        maximoSimultaneo = Math.max(maximoSimultaneo, emAndamento)
        await new Promise((r) => setTimeout(r, 50))
        emAndamento -= 1
        return []
      }) as typeof invoke)
      fireEvent.click(screen.getByRole('button', { name: '24 h' }))
      await act(() => vi.advanceTimersByTimeAsync(500))
      expect(maximoSimultaneo).toBe(1)
    })

    it('pico de CPU e RAM subindo viram achados com hora, números e hipótese', async () => {
      const onNavegar = await abrir24h({ horas: { cpu_uso: horasDe(COMPLETO), ram_uso: horasDe([60, 65, 72, 80, 82, 84]) } })
      // o primeiro da lista (Pico de CPU, mesma gravidade) já vem aberto
      expect(screen.getByRole('button', { name: /Pico de CPU por volta das 03:00/ })).toHaveAttribute('aria-expanded', 'true')
      fireEvent.click(screen.getByRole('button', { name: /RAM subindo há 6 horas/ }))
      expect(screen.getByText(/Hora de maior uso: 03:00 \(horário local\), média de 85%/)).toBeInTheDocument()
      expect(screen.getAllByText('hipótese').length).toBeGreaterThan(0)
      fireEvent.click(screen.getByRole('button', { name: /Abrir Liberar RAM/ }))
      expect(onNavegar).toHaveBeenCalledWith('liberar-ram')
    })

    it('menos de 6 horas completas: diz quantas há e quantas faltam e não palpita', async () => {
      await abrir24h({ horas: { cpu_uso: horasDe([20, 20, 20, 90], [3]), ram_uso: horasDe([50, 55, 60, 70]) } })
      expect(screen.getByRole('heading', { name: 'Coletando dados' })).toBeInTheDocument()
      expect(screen.getByText(/pelo menos 6 horas completas.*Há 3; faltam 3/)).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: /Pico de CPU/ })).not.toBeInTheDocument()
      expect(screen.queryByRole('heading', { name: 'Tudo certo' })).not.toBeInTheDocument()
    })

    it('"Tudo certo" diz o que foi verificado na janela de 24 h', async () => {
      await abrir24h({ horas: { cpu_uso: horasDe([30, 31, 30, 29, 30, 31]), ram_uso: horasDe([50, 50, 49, 51, 50, 50]) } })
      expect(screen.getByRole('heading', { name: 'Tudo certo' })).toBeInTheDocument()
      expect(screen.getByText(/Verificados: tendência de CPU por hora do dia, tendência de RAM, disco e a coleta/)).toBeInTheDocument()
    })

    it('falha ao ler as horas: avisa que está indisponível em vez de dizer que está tudo certo', async () => {
      preparar()
      await abrir()
      invokeMock.mockImplementation((async (comando: string) => {
        if (comando === 'get_historico_horas') throw new Error('banco')
        if (comando === 'get_historico') return []
        return ({ ...RESPOSTAS, get_metricas_disco: DISCO_FOLGADO } as Record<string, unknown>)[comando]
      }) as typeof invoke)
      fireEvent.click(screen.getByRole('button', { name: '24 h' }))
      await act(() => vi.advanceTimersByTimeAsync(200))
      expect(screen.getByRole('heading', { name: 'Diagnóstico indisponível' })).toBeInTheDocument()
      expect(screen.queryByRole('heading', { name: 'Tudo certo' })).not.toBeInTheDocument()
    })

    it('coleta parada pausa as tendências e some com os gráficos', async () => {
      await abrir24h({
        comandos: { get_metricas_cpu: new Error('coleta parada') },
        horas: { cpu_uso: horasDe(COMPLETO), ram_uso: horasDe([60, 65, 72, 80, 82, 84]) },
      })
      expect(screen.getByRole('button', { name: /Coleta parada/ })).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: /Pico de CPU/ })).not.toBeInTheDocument()
      expect(screen.queryByRole('region', { name: /últimas 24 h/ })).not.toBeInTheDocument()
    })
  })

  describe('gráficos de 24 h', () => {
    it('CPU e RAM por hora, com resumo em texto e a hora incompleta explicada na legenda', async () => {
      preparar({ horas: { cpu_uso: horasDe([20, 30, 90, 40], [3]), ram_uso: horasDe([50, 55]) } })
      await abrir()
      const cpu = screen.getByRole('region', { name: 'CPU, últimas 24 h' })
      expect(within(cpu).getByRole('img', { name: /Maior média por hora: 90% às 02:00\. 1 hora incompleta\./ })).toBeInTheDocument()
      expect(within(cpu).getByText('Hora incompleta (poucos dados)')).toBeInTheDocument()
      expect(cpu.querySelectorAll('rect')).toHaveLength(4)
      expect(cpu.querySelectorAll('title')[3]).toHaveTextContent('03:00 · média 40% · hora incompleta')
      const ram = screen.getByRole('region', { name: 'RAM, últimas 24 h' })
      expect(within(ram).getByRole('img', { name: /Maior média por hora: 55% às 01:00/ })).toBeInTheDocument()
    })

    it('sem conseguir ler as horas, o painel avisa e a análise de 5 min segue', async () => {
      preparar()
      invokeMock.mockImplementation((async (comando: string, args?: Record<string, unknown>) => {
        if (comando === 'get_historico_horas') throw new Error('banco')
        if (comando === 'get_historico') return serie(String(args?.tipo) === 'ram_uso' ? 50 : 30, 300)
        return ({ ...RESPOSTAS, get_metricas_disco: DISCO_FOLGADO } as Record<string, unknown>)[comando]
      }) as typeof invoke)
      await abrir()
      expect(screen.getAllByText('Não foi possível ler o histórico por hora agora.')).toHaveLength(2)
      expect(screen.getByRole('heading', { name: 'Tudo certo' })).toBeInTheDocument()
    })
  })

  it('o aviso de premissa leva aos limiares de Configurações', async () => {
    preparar()
    const onNavegar = await abrir()
    expect(screen.getByText(/Os limiares são/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Ajustar em Configurações/ }))
    expect(onNavegar).toHaveBeenCalledWith('configuracoes')
  })

  it('histórico indisponível: avisa em vez de dizer que está tudo certo', async () => {
    preparar()
    invokeMock.mockImplementation((async (comando: string) => {
      if (comando === 'get_historico') throw new Error('banco')
      return ({ ...RESPOSTAS, get_metricas_disco: DISCO_FOLGADO } as Record<string, unknown>)[comando]
    }) as typeof invoke)
    await abrir()
    expect(screen.getByRole('heading', { name: 'Diagnóstico indisponível' })).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Tudo certo' })).not.toBeInTheDocument()
  })
})
