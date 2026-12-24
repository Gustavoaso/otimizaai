import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, cleanup, render as renderizar, screen, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import userEvent from '@testing-library/user-event'
import { Sidebar } from './Sidebar'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { responderComando } from '../../testes/respostas-tauri'
import { ajustesPendentes, formatarGravado, segundosGravados } from '../../hooks/useResumoSidebar'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

const render = (tela: React.ReactElement) => renderizar(tela, { wrapper: ProvedorMetricas })

const AJUSTE = { ajuste: 'game_dvr', titulo: 't', descricao: '', categoria: 'desempenho', risco: 'baixo', fonte_ganho: 'sem_prova', exige_admin: false, aplicado: false, erro_leitura: null, registro_id: null, aplicado_em: null }
const HORAS = (amostras: number[]) => amostras.map((n, i) => ({ hora: 1_700_000_000 + i * 3600, media: 10, minimo: 0, maximo: 20, amostras: n, incompleta: false }))

describe('Sidebar', () => {
  // Com chaves: função devolvida pelo beforeEach seria executada como limpeza
  beforeEach(() => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
  })
  afterEach(() => cleanup())

  it('mostra a marca OtimizaAí', () => {
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(document.querySelector('aside')).toBeTruthy()
    expect(screen.getByText('OtimizaAí')).toBeInTheDocument()
  })

  it('agrupa os itens como no mockup: Monitoramento, Ferramentas, Jogos e Sistema', () => {
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    const grupo = (nome: string) => within(screen.getByRole('group', { name: nome }))
    expect(grupo('Monitoramento').getAllByRole('button').map((b) => b.textContent)).toEqual(['Visão Geral', 'CPU', 'GPU', 'RAM', 'Disco', 'Rede'])
    expect(grupo('Ferramentas').getAllByRole('button').map((b) => b.textContent)).toEqual([
      'Diagnóstico',
      'Otimizações',
      'Liberar RAM',
      'Limpeza de disco',
      'Explorar disco',
    ])
    expect(grupo('Jogos').getAllByRole('button').map((b) => b.textContent)).toEqual(['Vai rodar?'])
    expect(grupo('Sistema').getAllByRole('button').map((b) => b.textContent)).toEqual(['Configurações'])
  })

  it('marca só o item ativo com aria-current', () => {
    render(<Sidebar activeItem="cpu" onNavigate={vi.fn()} />)
    expect(screen.getByRole('button', { name: 'CPU' })).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('button', { name: 'Visão Geral' })).not.toHaveAttribute('aria-current')
  })

  it('clicar em Explorar disco chama onNavigate com "explorar-disco"', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    await userEvent.click(screen.getByRole('button', { name: 'Explorar disco' }))
    expect(onNavigate).toHaveBeenCalledWith('explorar-disco')
  })

  it('Diagnóstico leva à tela Diagnóstico', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    await userEvent.click(screen.getByRole('button', { name: 'Diagnóstico' }))
    expect(onNavigate).toHaveBeenCalledWith('diagnostico')
  })

  it('clicar em CPU chama onNavigate com "cpu"', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    await userEvent.click(screen.getByText('CPU'))
    expect(onNavigate).toHaveBeenCalledWith('cpu')
  })

  it('entra em Jogos > Vai rodar? e navega', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    await userEvent.click(screen.getByRole('button', { name: 'Vai rodar?' }))
    expect(onNavigate).toHaveBeenCalledWith('vai-rodar')
  })

  it('o rodapé de métricas antigo saiu: não há "CPU T" nem "GPU %"', () => {
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(screen.queryByText('CPU T')).not.toBeInTheDocument()
    expect(screen.queryByText('GPU %')).not.toBeInTheDocument()
  })
})

describe('Sidebar: rodapé do histórico', () => {
  afterEach(() => cleanup())

  it('diz que lê o histórico enquanto o banco não responde', () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(screen.getByText('Histórico 24 h')).toBeInTheDocument()
    expect(screen.getByText('Lendo histórico…')).toBeInTheDocument()
  })

  it('mostra o tempo gravado em horas e minutos', async () => {
    // 3600 + 3600 + 1200 amostras de 1 s = 2 h 20 min
    invokeMock.mockImplementation(responderComando({ get_historico_horas: HORAS([3600, 3600, 1200]) }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(await screen.findByText('02:20 gravados')).toBeInTheDocument()
  })

  it('diz "indisponível" quando o banco não responde, sem inventar um tempo', async () => {
    invokeMock.mockImplementation(responderComando({ get_historico_horas: new Error('sem banco') }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(await screen.findByText('Histórico indisponível')).toBeInTheDocument()
    expect(screen.queryByText(/gravados/)).not.toBeInTheDocument()
  })
})

describe('Sidebar: contadores', () => {
  afterEach(() => cleanup())

  it('Otimizações mostra quantos ajustes ainda não foram aplicados', async () => {
    invokeMock.mockImplementation(responderComando({ get_ajustes: [AJUSTE, AJUSTE, { ...AJUSTE, aplicado: true }] }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(await screen.findByRole('button', { name: 'Otimizações, 2 ajustes pendentes' })).toHaveTextContent('2')
  })

  it('sem ajuste pendente, ou sem resposta, não mostra número', async () => {
    invokeMock.mockImplementation(responderComando({ get_ajustes: [{ ...AJUSTE, aplicado: true }] }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    await act(async () => {})
    expect(screen.getByRole('button', { name: 'Otimizações' })).toHaveTextContent(/^Otimizações$/)
    cleanup()

    invokeMock.mockImplementation(responderComando({ get_ajustes: new Error('sem registro') }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    await act(async () => {})
    expect(screen.getByRole('button', { name: 'Otimizações' })).toHaveTextContent(/^Otimizações$/)
  })

  it('Diagnóstico mostra quantos achados Crítico ou Atenção há (disco cheio é um achado)', async () => {
    invokeMock.mockImplementation(responderComando())
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(await screen.findByRole('button', { name: 'Diagnóstico, 1 achado' })).toHaveTextContent('1')
  })

  it('Diagnóstico não mostra número quando não há achado', async () => {
    const disco = [{ nome: 'disco-exemplo', ponto_montagem: '/', usado_gb: 100, total_gb: 500, uso_pct: 20, tipo: 'SSD', saude: 'Ok' }]
    invokeMock.mockImplementation(responderComando({ get_metricas_disco: disco }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    await act(async () => {})
    expect(screen.getByRole('button', { name: 'Diagnóstico' })).toHaveTextContent(/^Diagnóstico$/)
  })
})

describe('Sidebar: regras do rodapé e dos contadores', () => {
  it('soma as amostras por hora e formata em hh:mm, sem passar de 24:00', () => {
    expect(segundosGravados(HORAS([3600, 1800]))).toBe(5400)
    expect(formatarGravado(0)).toBe('00:00')
    expect(formatarGravado(18 * 3600 + 42 * 60 + 59)).toBe('18:42')
    expect(formatarGravado(30 * 3600)).toBe('24:00')
    expect(formatarGravado(-5)).toBe('00:00')
  })

  it('ignora amostras inválidas e listas que não são listas', () => {
    expect(segundosGravados([{ hora: 0, media: 0, minimo: 0, maximo: 0, amostras: Number.NaN, incompleta: false }, ...HORAS([60])])).toBe(60)
    expect(ajustesPendentes(null)).toBe(0)
    expect(ajustesPendentes(undefined)).toBe(0)
    expect(ajustesPendentes('x')).toBe(0)
    expect(ajustesPendentes([AJUSTE, { ...AJUSTE, aplicado: true }, { ...AJUSTE, erro_leitura: 'sem acesso' }])).toBe(1)
  })
})

describe('Sidebar: Benchmark de FPS e versão nova', () => {
  afterEach(() => cleanup())

  it('fora do Windows mostra o Benchmark de FPS desativado, com "só no Windows"', async () => {
    invokeMock.mockImplementation(responderComando({ get_plataforma: 'macos' }))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    const botao = await screen.findByRole('button', { name: /Benchmark de FPS/ })
    expect(botao).toBeDisabled()
    expect(botao).toHaveTextContent('só no Windows')
  })

  it('no Windows o Benchmark de FPS é uma entrada ativa que navega', async () => {
    invokeMock.mockImplementation(responderComando({ get_plataforma: 'windows' }))
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    const botao = await screen.findByRole('button', { name: 'Benchmark de FPS' })
    expect(botao).toBeEnabled()
    expect(screen.queryByText('só no Windows')).not.toBeInTheDocument()
    await userEvent.click(botao)
    expect(onNavigate).toHaveBeenCalledWith('benchmark')
  })

  it('sem resposta da plataforma não mostra nenhuma entrada do Benchmark', async () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    await screen.findByText('Vai rodar?')
    await act(async () => {})
    expect(screen.queryByText(/Benchmark de FPS/)).not.toBeInTheDocument()
  })

  it('mostra aviso com texto e abre Configurações quando há versão nova', async () => {
    const { ContextoAtualizacao } = await import('../../hooks/atualizacao')
    const base = {
      suportado: true, versaoAtual: '0.1.0', erro: null, config: null,
      verificar: async () => {}, instalar: async () => {}, reiniciar: async () => {}, definirAutomatica: async () => null,
    }
    invokeMock.mockImplementation(() => new Promise(() => {}))
    const onNavigate = vi.fn()
    renderizar(
      <ContextoAtualizacao.Provider value={{ ...base, fase: { tipo: 'disponivel', versao: '0.2.0', notas: null } }}>
        <Sidebar activeItem="visao-geral" onNavigate={onNavigate} />
      </ContextoAtualizacao.Provider>,
      { wrapper: ProvedorMetricas },
    )
    await userEvent.click(screen.getByRole('button', { name: 'Versão 0.2.0 disponível' }))
    expect(onNavigate).toHaveBeenCalledWith('configuracoes')
  })

  it('sem versão nova não mostra aviso', () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(screen.queryByText(/disponível$/)).not.toBeInTheDocument()
  })
})
