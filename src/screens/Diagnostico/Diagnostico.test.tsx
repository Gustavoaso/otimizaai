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

interface Cenario {
  historico?: Record<string, ReturnType<typeof serie>>
  comandos?: Record<string, unknown>
}

// Respostas padrão: tudo calmo; cada teste troca só o que importa
function preparar({ historico = {}, comandos = {} }: Cenario = {}) {
  const padrao = {
    ...RESPOSTAS,
    get_metricas_disco: DISCO_FOLGADO,
    get_metricas_ram: { usada_mb: 8192, total_mb: 16384, uso_pct: 50, swap_usada_mb: 0, swap_total_mb: 2048, swap_uso_pct: 0 },
    get_lista_ram: { gerado_em: 0, livre_bytes: 0, total_bytes: 0, elegiveis: 4, grupos: GRUPOS },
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
  beforeEach(() => vi.useFakeTimers())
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
    expect(screen.getByText(/Há 59 s; faltam 3 min/)).toBeInTheDocument()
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

  it('janela: 60 min refaz a consulta com 3600 s; 24 h fica desabilitada com aviso', async () => {
    preparar()
    await abrir()
    const vinte4 = screen.getByRole('button', { name: '24 h' })
    expect(vinte4).toBeDisabled()
    expect(vinte4).toHaveAccessibleDescription(/tendências chegam na próxima etapa/)
    expect(screen.getByRole('button', { name: '5 min' })).toHaveAttribute('aria-pressed', 'true')

    invokeMock.mockClear()
    fireEvent.click(screen.getByRole('button', { name: '60 min' }))
    await act(() => vi.advanceTimersByTimeAsync(100))
    expect(screen.getByRole('button', { name: '60 min' })).toHaveAttribute('aria-pressed', 'true')
    expect(invokeMock).toHaveBeenCalledWith('get_historico', { tipo: 'ram_uso', ultimosSegundos: 3600 })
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
