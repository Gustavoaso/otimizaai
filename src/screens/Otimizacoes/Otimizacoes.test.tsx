import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { Otimizacoes } from './Otimizacoes'
import { HISTORICO, responderOtimizacoes } from '../../testes/otimizacoes-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)
const botao = (nome: string | RegExp) => screen.getByRole('button', { name: nome })
const GAME_DVR = 'Desligar gravação em segundo plano (Game DVR)'

async function abrir(trocas: Record<string, unknown> = {}, erros: Record<string, string> = {}) {
  invokeMock.mockImplementation(responderOtimizacoes(trocas, erros))
  render(<Otimizacoes />)
  await screen.findByRole('heading', { name: /Desempenho/ })
}

describe('Otimizações: ajustes', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('mostra "Lendo…" e depois ajustes por categoria e o cartão da Onda 3', async () => {
    invokeMock.mockImplementation(responderOtimizacoes())
    render(<Otimizacoes />)
    expect(screen.getByRole('status')).toHaveTextContent('Lendo os ajustes…')
    await screen.findByRole('heading', { name: /Desempenho/ })
    expect(screen.queryByRole('group', { name: 'Perfis' })).not.toBeInTheDocument()
    expect(screen.getByRole('tab', { name: 'Ajustes' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: /Privacidade e conforto/ })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: /chega na Onda 3/ })).toBeInTheDocument()
    expect(screen.getByText('4 ajustes disponíveis · nada muda sem o seu OK.')).toBeInTheDocument()
  })

  it('estado vem em texto: aplicado há 2 dias, não aplicado e sem leitura (sem botão de aplicar)', async () => {
    // Só o relógio é falso (o fixture é de 1_765_000_000 s); os timers de verdade seguem
    vi.useFakeTimers({ toFake: ['Date'], now: 1_765_000_000 * 1000 })
    try {
      await abrir()
    } finally {
      vi.useRealTimers()
    }
    expect(screen.getByText('Aplicado')).toBeInTheDocument()
    expect(screen.getAllByText('Não aplicado')).toHaveLength(2)
    expect(screen.getByText('Sem leitura')).toBeInTheDocument()
    expect(screen.getByText('Não consegui ler a chave do registro.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Aplicar Dicas/ })).not.toBeInTheDocument()
    expect(screen.getByText(/Aplicado há 2 dias/)).toBeInTheDocument()
  })

  it('aplicar pede confirmação: cancelar não chama o backend; confirmar aplica e oferece Desfazer', async () => {
    await abrir()
    fireEvent.click(botao(`Aplicar ${GAME_DVR}`))
    const caixa = screen.getByRole('dialog', { name: `Aplicar: ${GAME_DVR}?` })
    fireEvent.click(within(caixa).getByRole('button', { name: 'Cancelar' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('aplicar_ajuste')).toHaveLength(0)

    fireEvent.click(botao(`Aplicar ${GAME_DVR}`))
    expect(chamadas('aplicar_ajuste')).toHaveLength(0)
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Aplicar' }))
    await waitFor(() => expect(chamadas('aplicar_ajuste')).toEqual([['aplicar_ajuste', { ajuste: 'game_dvr' }]]))

    const resultado = await screen.findByRole('status', { name: 'Resultado da ação' })
    expect(resultado).toHaveTextContent('Aplicado')
    fireEvent.click(within(resultado).getByRole('button', { name: 'Desfazer' }))
    await waitFor(() => expect(chamadas('desfazer_otimizacao')).toEqual([['desfazer_otimizacao', { registroId: 77 }]]))
    expect(await screen.findByText('2 itens devolvidos ao valor anterior')).toBeInTheDocument()
  })

  it('"já estava assim" não oferece Desfazer', async () => {
    await abrir({ aplicar_ajuste: { ajuste: 'game_dvr', estado: 'ja_aplicado', registro_id: null } })
    fireEvent.click(botao(`Aplicar ${GAME_DVR}`))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Aplicar' }))
    const resultado = await screen.findByRole('status', { name: 'Resultado da ação' })
    expect(resultado).toHaveTextContent('Já estava assim')
    expect(within(resultado).queryByRole('button', { name: 'Desfazer' })).not.toBeInTheDocument()
  })

  it('Desfazer direto na linha do ajuste aplicado usa o registro dele', async () => {
    await abrir()
    fireEvent.click(botao('Desfazer Desligar efeitos de transparência'))
    await waitFor(() => expect(chamadas('desfazer_otimizacao')).toEqual([['desfazer_otimizacao', { registroId: 11 }]]))
  })

  it('erro ao aplicar aparece uma vez só e a lista continua', async () => {
    await abrir({}, { aplicar_ajuste: 'Outra otimização está em andamento.' })
    fireEvent.click(botao(`Aplicar ${GAME_DVR}`))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Aplicar' }))
    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(1))
    expect(screen.getByRole('alert')).toHaveTextContent('Outra otimização está em andamento.')
    expect(botao(`Aplicar ${GAME_DVR}`)).toBeEnabled()
  })

  it('erro ao ler mostra a mensagem e "Tentar de novo" lê outra vez', async () => {
    invokeMock.mockImplementation(responderOtimizacoes({}, { get_ajustes: 'Não consegui ler.' }))
    render(<Otimizacoes />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Não consegui ler.')
    invokeMock.mockImplementation(responderOtimizacoes())
    fireEvent.click(botao('Tentar de novo'))
    await screen.findByRole('heading', { name: /Desempenho/ })
  })

  it('Esc fecha a confirmação sem aplicar', async () => {
    await abrir()
    fireEvent.click(botao(`Aplicar ${GAME_DVR}`))
    fireEvent.keyDown(document, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('aplicar_ajuste')).toHaveLength(0)
  })
})

describe('Otimizações: apps de inicialização', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  async function abrirAba() {
    await abrir()
    fireEvent.click(screen.getByRole('tab', { name: 'Apps de inicialização' }))
  }
  const interruptor = (nome: string) => screen.getByRole('switch', { name: `Iniciar ${nome} com o sistema` })

  it('marcar vira mudança pendente com texto, mostra a previsão e só aplica depois da revisão', async () => {
    await abrirAba()
    expect(interruptor('Spotify')).toHaveAttribute('aria-checked', 'true')
    fireEvent.click(interruptor('Spotify'))
    fireEvent.click(interruptor('Discord'))
    expect(screen.getAllByText('Pendente')).toHaveLength(2)
    expect(screen.getByRole('region', { name: 'Mudanças pendentes' })).toHaveTextContent('2 mudanças pendentes')
    expect(screen.getByText('Depois de aplicar')).toBeInTheDocument()
    expect(chamadas('aplicar_inicializacao')).toHaveLength(0)

    fireEvent.click(botao('Revisar e aplicar'))
    expect(chamadas('aplicar_inicializacao')).toHaveLength(0)
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Aplicar' }))
    await waitFor(() =>
      expect(chamadas('aplicar_inicializacao')).toEqual([['aplicar_inicializacao', { mudancas: [{ id: 'Spotify', ligar: false }, { id: 'Discord', ligar: false }] }]]),
    )
    const resultado = await screen.findByRole('status', { name: 'Resultado da ação' })
    expect(resultado).toHaveTextContent('Apps ativos na inicialização: 3 para 1 (medido agora)')
    fireEvent.click(within(resultado).getByRole('button', { name: 'Desfazer Spotify' }))
    await waitFor(() => expect(chamadas('desfazer_otimizacao')).toEqual([['desfazer_otimizacao', { registroId: 31 }]]))
  })

  it('marcar e desmarcar de volta não deixa mudança; Limpar marcações zera tudo', async () => {
    await abrirAba()
    fireEvent.click(interruptor('Spotify'))
    fireEvent.click(interruptor('Spotify'))
    expect(screen.queryByRole('region', { name: 'Mudanças pendentes' })).not.toBeInTheDocument()
    fireEvent.click(interruptor('Teams'.replace('Teams', 'Microsoft Teams')))
    fireEvent.click(botao('Limpar marcações'))
    expect(screen.queryByRole('region', { name: 'Mudanças pendentes' })).not.toBeInTheDocument()
  })

  it('"Desfazer tudo" usa o lote da inicialização', async () => {
    await abrirAba()
    fireEvent.click(interruptor('Spotify'))
    fireEvent.click(botao('Revisar e aplicar'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Aplicar' }))
    const resultado = await screen.findByRole('status', { name: 'Resultado da ação' })
    fireEvent.click(within(resultado).getByRole('button', { name: 'Desfazer tudo' }))
    await waitFor(() => expect(chamadas('desfazer_lote_otimizacao')).toEqual([['desfazer_lote_otimizacao', { loteId: 21 }]]))
  })

  it('filtra por "Não iniciam" e busca por nome', async () => {
    await abrirAba()
    fireEvent.click(screen.getByRole('button', { name: 'Não iniciam 1' }))
    expect(screen.getByText('Microsoft Teams')).toBeInTheDocument()
    expect(screen.queryByText('Spotify')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Todos 4' }))
    fireEvent.change(screen.getByRole('searchbox', { name: 'Buscar app' }), { target: { value: 'disc' } })
    expect(screen.getByText('Discord')).toBeInTheDocument()
    expect(screen.queryByText('Spotify')).not.toBeInTheDocument()
  })

  it('sem apps na inicialização: explica e oferece "Verificar de novo"', async () => {
    await abrir({ get_inicializacao: { apps: [], ativos: 0 } })
    fireEvent.click(screen.getByRole('tab', { name: 'Apps de inicialização' }))
    expect(screen.getByRole('heading', { name: 'Nenhum app inicia com o sistema' })).toBeInTheDocument()
    fireEvent.click(botao('Verificar de novo'))
    await waitFor(() => expect(chamadas('get_inicializacao').length).toBeGreaterThan(1))
  })
})

describe('Otimizações: histórico', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('lista os lotes dos últimos 30 dias e desfaz o lote', async () => {
    await abrir({ get_historico_otimizacoes: HISTORICO })
    fireEvent.click(screen.getByRole('tab', { name: 'Histórico' }))
    expect(await screen.findByText('Lote antigo (perfil jogo)')).toBeInTheDocument()
    expect(screen.getByText(/apps na inicialização: 3 para 2/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Desfazer o lote/ }))
    await waitFor(() => expect(chamadas('desfazer_lote_otimizacao')).toEqual([['desfazer_lote_otimizacao', { loteId: 9 }]]))
  })

  it('sem registros mostra o estado vazio', async () => {
    await abrir()
    fireEvent.click(screen.getByRole('tab', { name: 'Histórico' }))
    expect(await screen.findByRole('heading', { name: 'Nenhuma otimização nos últimos 30 dias' })).toBeInTheDocument()
  })
})
