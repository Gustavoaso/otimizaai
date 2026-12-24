import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, cleanup, render as renderizar, screen } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import userEvent from '@testing-library/user-event'
import { Sidebar } from './Sidebar'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import { RESPOSTAS, responderComando } from '../../testes/respostas-tauri'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

// O rodapé lê as métricas do provedor
const render = (tela: React.ReactElement) => renderizar(tela, { wrapper: ProvedorMetricas })

describe('Sidebar', () => {
  // Com chaves: função devolvida pelo beforeEach seria executada como limpeza
  beforeEach(() => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
  })
  it('renderiza sem erro', () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    // Apenas verificar que não lançou exceção é suficiente; o próximo teste valida conteúdo
    expect(document.querySelector('aside')).toBeTruthy()
  })

  it('contém o texto OtimizaAí', () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    // O logo é composto por texto + span inline, então o textContent total é "OtimizaAí";
    // RTL recomenda função matcher para texto distribuído entre nós filhos
    const elemento = screen.getByText((_content, element) => element?.textContent === 'OtimizaAí')
    expect(elemento).toBeInTheDocument()
  })

  it('exibe o item Visão Geral', () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    expect(screen.getByText('Visão Geral')).toBeInTheDocument()
  })

  it('clicar em Explorar disco chama onNavigate com "explorar-disco"', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    await userEvent.click(screen.getByRole('button', { name: 'Explorar disco' }))
    expect(onNavigate).toHaveBeenCalledWith('explorar-disco')
  })

  it('a seção Diagnóstico leva à tela Diagnóstico', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    expect(screen.getAllByText('Diagnóstico')).toHaveLength(2) // título da seção e item
    await userEvent.click(screen.getByRole('button', { name: 'Diagnóstico' }))
    expect(onNavigate).toHaveBeenCalledWith('diagnostico')
  })

  it('clicar em CPU chama onNavigate com "cpu"', async () => {
    const usuario = userEvent.setup()
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)

    await usuario.click(screen.getByText('CPU'))
    expect(onNavigate).toHaveBeenCalledWith('cpu')
  })
})

describe('Sidebar: rodapé', () => {
  afterEach(() => cleanup())

  const valor = (rotulo: string) => screen.getByText(rotulo).parentElement?.textContent

  async function abrir() {
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    await act(async () => {})
  }

  const todos = () => ['CPU T', 'GPU T', 'CPU %', 'GPU %'].map(valor)

  it('diz "carregando" antes da primeira leitura', async () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    await abrir()
    expect(todos()).toEqual(['CPU TCarregando…', 'GPU TCarregando…', 'CPU %Carregando…', 'GPU %Carregando…'])
  })

  it('mostra a leitura real e diz o que o sistema não entrega', async () => {
    invokeMock.mockImplementation(responderComando())
    await abrir()
    expect(todos()).toEqual(['CPU T62°C', 'GPU TIndisponível', 'CPU %55%', 'GPU %Indisponível'])
  })

  it('mostra a GPU quando há leitura, inclusive uso zero', async () => {
    const gpu = { ...(RESPOSTAS['get_metricas_gpu'] as object), uso_pct: 0, temperatura_c: 48 }
    invokeMock.mockImplementation(responderComando({ get_metricas_gpu: gpu }))
    await abrir()
    expect(valor('GPU T')).toBe('GPU T48°C')
    expect(valor('GPU %')).toBe('GPU %0%')
  })

  it('diz "indisponível" quando a coleta falha', async () => {
    invokeMock.mockImplementation(async () => Promise.reject('sem IPC'))
    await abrir()
    expect(todos()).toEqual(['CPU TIndisponível', 'GPU TIndisponível', 'CPU %Indisponível', 'GPU %Indisponível'])
  })

  it('entra em Jogos > Vai rodar? e navega', async () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    await userEvent.click(screen.getByRole('button', { name: 'Vai rodar?' }))
    expect(onNavigate).toHaveBeenCalledWith('vai-rodar')
  })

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
    // Plataforma que nunca responde
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    await screen.findByText('Vai rodar?')
    await act(async () => {})
    expect(screen.queryByText(/Benchmark de FPS/)).not.toBeInTheDocument()
  })
})

describe('Sidebar: versão nova (RN29.7)', () => {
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
    cleanup()
  })

  it('sem versão nova não mostra aviso', () => {
    invokeMock.mockImplementation(() => new Promise(() => {}))
    render(<Sidebar activeItem="visao-geral" onNavigate={vi.fn()} />)
    expect(screen.queryByText(/disponível$/)).not.toBeInTheDocument()
    cleanup()
  })
})
