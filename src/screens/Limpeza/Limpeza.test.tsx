import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { Limpeza } from './Limpeza'
import { HISTORICO, PLANO_VAZIO, RESULTADO_MOVER, responderLimpeza } from '../../testes/limpeza-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

// Guarda quem ouve cada evento para o teste "emitir" como o Rust faz
const ouvintes = vi.hoisted(() => new Map<string, (e: { payload: unknown }) => void>())
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (nome: string, f: (e: { payload: unknown }) => void) => {
    ouvintes.set(nome, f)
    return () => ouvintes.delete(nome)
  }),
}))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)
const barra = () => screen.getByRole('region', { name: 'Ação da limpeza' })
const botao = (nome: string | RegExp) => screen.getByRole('button', { name: nome })

async function abrir(trocas: Record<string, unknown> = {}, erros: Record<string, string> = {}) {
  invokeMock.mockImplementation(responderLimpeza(trocas, erros))
  render(<Limpeza />)
  await screen.findByRole('heading', { name: 'Temporários do usuário' })
}

describe('Limpeza: barra de progresso', () => {
  afterEach(cleanup)

  it('é indeterminada (sem valor) e rotulada em texto enquanto analisa', () => {
    invokeMock.mockImplementation(responderLimpeza())
    render(<Limpeza />)
    const barraAnalise = screen.getByRole('progressbar', { name: 'Analisando' })
    expect(barraAnalise).not.toHaveAttribute('aria-valuenow')
  })

  it('mostra o tempo decorrido enquanto analisa', () => {
    invokeMock.mockImplementation(responderLimpeza())
    render(<Limpeza />)
    expect(screen.getByRole('timer', { name: 'Tempo decorrido' })).toHaveTextContent('00:00')
  })
})

describe('Limpeza: sugestões', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('mostra "Analisando…" e depois as categorias, com o total só da confiança alta', async () => {
    invokeMock.mockImplementation(responderLimpeza())
    render(<Limpeza />)
    expect(screen.getByRole('status')).toHaveTextContent('Analisando…')
    await screen.findByRole('heading', { name: 'Temporários do usuário' })
    expect(screen.getByText('Recomendado · confiança alta')).toBeInTheDocument()
    expect(screen.getByText('Revisar · confiança média')).toBeInTheDocument()
    // 9 + 1 + 24 = 34 MB marcados; instaladores e lixeira não
    expect(barra()).toHaveTextContent('34 MB selecionados · 3 itens')
    expect(screen.getByRole('img', { name: '34 MB marcados de 910 MB encontrados' })).toBeInTheDocument()
    expect(screen.getByRole('checkbox', { name: 'Marcar Temporários do usuário' })).toBeChecked()
    expect(screen.queryByRole('checkbox', { name: 'Marcar Instaladores em Downloads' })).not.toBeInTheDocument()
  })

  it('estado não depende só de cor: a confiança e a lixeira têm texto', async () => {
    await abrir()
    expect(screen.getAllByText('Confiança alta')).toHaveLength(2)
    expect(screen.getByText('Confiança média')).toBeInTheDocument()
    expect(screen.getByText('Só apagar de vez')).toBeInTheDocument()
  })

  it('abrir "Revisar" e marcar um item da média soma no total', async () => {
    await abrir()
    fireEvent.click(botao('Revisar Instaladores em Downloads'))
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar obs-installer.exe' }))
    expect(barra()).toHaveTextContent('130 MB selecionados · 4 itens')
    expect(screen.getByText(/1 item marcado por você/)).toBeInTheDocument()
  })

  it('desmarcar uma categoria de confiança alta tira os itens e desliga o botão Mover', async () => {
    await abrir()
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Temporários do usuário' }))
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Cache dos navegadores' }))
    expect(barra()).toHaveTextContent('0 MB selecionados · 0 itens')
    expect(botao('Mover para a lixeira')).toBeDisabled()
  })

  it('nada é movido antes da confirmação; Cancelar não chama o backend', async () => {
    await abrir()
    fireEvent.click(botao('Mover para a lixeira'))
    const caixa = screen.getByRole('dialog', { name: 'Mover 34 MB para a lixeira?' })
    expect(within(caixa).getByText(/vai para a lixeira do sistema e dá para desfazer|dá para desfazer/)).toBeInTheDocument()
    expect(chamadas('executar_limpeza')).toHaveLength(0)
    fireEvent.click(within(caixa).getByRole('button', { name: 'Cancelar' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('executar_limpeza')).toHaveLength(0)
  })

  it('Esc fecha a confirmação sem mover', async () => {
    await abrir()
    fireEvent.click(botao('Mover para a lixeira'))
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('executar_limpeza')).toHaveLength(0)
  })

  it('Esc fecha a confirmação mesmo com o foco fora da caixa e devolve o foco ao botão que abriu', async () => {
    await abrir()
    const abridor = botao('Mover para a lixeira')
    abridor.focus()
    fireEvent.click(abridor)
    const caixa = screen.getByRole('dialog')
    expect(caixa).toContainElement(document.activeElement as HTMLElement)
    ;(document.activeElement as HTMLElement).blur()
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(abridor).toHaveFocus()
  })

  it('Tab e Shift+Tab ciclam dentro da confirmação', async () => {
    await abrir()
    fireEvent.click(botao('Mover para a lixeira'))
    const caixa = within(screen.getByRole('dialog'))
    const cancelar = caixa.getByRole('button', { name: 'Cancelar' })
    const mover = caixa.getByRole('button', { name: 'Mover para a lixeira' })
    expect(mover).toHaveFocus()
    expect(fireEvent.keyDown(mover, { key: 'Tab' })).toBe(false)
    expect(cancelar).toHaveFocus()
    expect(fireEvent.keyDown(cancelar, { key: 'Tab', shiftKey: true })).toBe(false)
    expect(mover).toHaveFocus()
    // foco que escapou para fora: Tab traz de volta para dentro
    ;(document.activeElement as HTMLElement).blur()
    expect(fireEvent.keyDown(document.body, { key: 'Tab' })).toBe(false)
    expect(cancelar).toHaveFocus()
  })

  it('confirmar manda os ids marcados e mostra o resumo, os pulados com motivo e o Desfazer', async () => {
    await abrir()
    fireEvent.click(botao('Mover para a lixeira'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Mover para a lixeira' }))
    await screen.findByText(RESULTADO_MOVER.resumo)
    expect(invokeMock).toHaveBeenCalledWith('executar_limpeza', { ids: [1, 2, 3] })
    expect(screen.getByText('O espaço só volta quando você esvaziar a lixeira.')).toBeInTheDocument()
    expect(screen.getByText('Em uso por outro programa')).toBeInTheDocument()
    expect(screen.getByText('Pulado')).toBeInTheDocument()
    expect(botao('Desfazer limpeza')).toBeInTheDocument()
  })

  it('Desfazer limpeza chama o backend e mostra o que voltou e o que ficou', async () => {
    await abrir()
    fireEvent.click(botao('Mover para a lixeira'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Mover para a lixeira' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Desfazer limpeza' }))
    await screen.findByText('1 item restaurado; 1 continua na lixeira.')
    expect(invokeMock).toHaveBeenCalledWith('desfazer_limpeza', { limpezaId: 7 })
    expect(screen.getByText('Já existe um arquivo nesse caminho; não foi sobrescrito')).toBeInTheDocument()
  })

  it('Concluir volta para uma análise nova', async () => {
    await abrir()
    fireEvent.click(botao('Mover para a lixeira'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Mover para a lixeira' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Concluir' }))
    await screen.findByRole('heading', { name: 'Temporários do usuário' })
    expect(chamadas('gerar_plano_limpeza')).toHaveLength(2)
  })

  it('erro ao mover mantém a lista e mostra o motivo', async () => {
    await abrir({}, { executar_limpeza: 'Já existe uma limpeza em andamento.' })
    fireEvent.click(botao('Mover para a lixeira'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Mover para a lixeira' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Já existe uma limpeza em andamento.')
    expect(screen.getByRole('heading', { name: 'Temporários do usuário' })).toBeInTheDocument()
  })

  it('apagar de vez: caixa extra com contagem e MB, foco em Cancelar, sem Desfazer depois', async () => {
    await abrir()
    fireEvent.click(botao('Apagar de vez…'))
    const caixa = screen.getByRole('dialog', { name: 'Apagar de vez a lixeira do sistema?' })
    expect(within(caixa).getByText('1 item · 300 MB')).toBeInTheDocument()
    expect(within(caixa).getByText('Não dá para desfazer.')).toBeInTheDocument()
    expect(within(caixa).getByRole('button', { name: 'Cancelar' })).toHaveFocus()
    fireEvent.click(within(caixa).getByRole('button', { name: 'Cancelar' }))
    expect(chamadas('apagar_de_vez_limpeza')).toHaveLength(0)

    fireEvent.click(botao('Apagar de vez…'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Apagar de vez' }))
    await screen.findByText('300 MB apagados de vez.')
    expect(invokeMock).toHaveBeenCalledWith('apagar_de_vez_limpeza', { ids: [6], confirmado: true })
    expect(screen.queryByRole('button', { name: 'Desfazer limpeza' })).not.toBeInTheDocument()
    expect(screen.getByText('Apagado de vez')).toBeInTheDocument()
  })

  it('a lixeira não tem caixa de marcar: não entra em "Mover para a lixeira"', async () => {
    await abrir()
    expect(screen.queryByRole('checkbox', { name: 'Marcar Lixeira do sistema' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Revisar Lixeira do sistema' })).not.toBeInTheDocument()
  })

  it('estado vazio: "Nada para limpar" e Analisar de novo', async () => {
    invokeMock.mockImplementation(responderLimpeza({ gerar_plano_limpeza: PLANO_VAZIO }))
    render(<Limpeza />)
    await screen.findByRole('heading', { name: 'Nada para limpar' })
    fireEvent.click(botao('Analisar de novo'))
    await waitFor(() => expect(chamadas('gerar_plano_limpeza')).toHaveLength(2))
  })

  it('erro na análise: mensagem e Tentar de novo', async () => {
    invokeMock.mockImplementation(responderLimpeza({}, { gerar_plano_limpeza: 'Não foi possível achar a pasta do usuário.' }))
    render(<Limpeza />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível achar a pasta do usuário.')
    invokeMock.mockImplementation(responderLimpeza())
    fireEvent.click(botao('Tentar de novo'))
    await screen.findByRole('heading', { name: 'Temporários do usuário' })
  })
})

describe('Limpeza: histórico', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('lista as limpezas com o estado em texto e Desfazer só onde cabe', async () => {
    await abrir({ get_historico_limpeza: HISTORICO })
    fireEvent.click(screen.getByRole('tab', { name: /^Histórico/ }))
    await screen.findByText('Desfazer disponível')
    expect(screen.getByText('Concluída')).toBeInTheDocument()
    expect(screen.getByText('Desfeita')).toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Desfazer limpeza' })).toHaveLength(1)
  })

  it('"Ver itens" mostra cada item com chip de estado', async () => {
    await abrir({ get_historico_limpeza: HISTORICO })
    fireEvent.click(screen.getByRole('tab', { name: /^Histórico/ }))
    const ver = await screen.findAllByRole('button', { name: /Ver itens da limpeza/ })
    fireEvent.click(ver[0] as HTMLElement)
    expect(screen.getByText('Na lixeira')).toBeInTheDocument()
    expect(screen.getByText('Sem permissão de acesso')).toBeInTheDocument()
  })

  it('Desfazer pelo histórico chama o backend e leva para o resultado', async () => {
    await abrir({ get_historico_limpeza: HISTORICO })
    fireEvent.click(screen.getByRole('tab', { name: /^Histórico/ }))
    fireEvent.click(await screen.findByRole('button', { name: 'Desfazer limpeza' }))
    await screen.findByText('1 item restaurado; 1 continua na lixeira.')
    expect(invokeMock).toHaveBeenCalledWith('desfazer_limpeza', { limpezaId: 7 })
  })

  it('sem registros: estado vazio com texto', async () => {
    await abrir()
    fireEvent.click(screen.getByRole('tab', { name: /^Histórico/ }))
    expect(await screen.findByText('Nenhuma limpeza nos últimos 30 dias')).toBeInTheDocument()
  })

  it('erro ao ler o histórico aparece como alerta', async () => {
    await abrir({}, { get_historico_limpeza: 'Não foi possível ler o histórico: x' })
    fireEvent.click(screen.getByRole('tab', { name: /^Histórico/ }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível ler o histórico: x')
  })
})

describe('Limpeza: automática (aviso semanal)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  async function abrirAutomatica() {
    await abrir()
    fireEvent.click(screen.getByRole('tab', { name: 'Automática' }))
    return screen.findByRole('switch', { name: 'Aviso semanal' })
  }

  it('vem desligada, só aviso, 1.000 MB, e deixa claro que nunca apaga sozinha', async () => {
    const chave = await abrirAutomatica()
    expect(chave).toHaveAttribute('aria-checked', 'false')
    expect(screen.getByText('Desligado')).toBeInTheDocument()
    expect(screen.getByRole('textbox', { name: 'Avisar acima de (MB)' })).toHaveValue('1000')
    expect(screen.getByText('Só aviso')).toBeInTheDocument()
    expect(screen.getByText(/Nada é movido até você abrir a Limpeza e confirmar/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Salvar' })).toBeDisabled()
  })

  it('ligar e salvar manda a configuração e confirma com texto', async () => {
    const chave = await abrirAutomatica()
    fireEvent.click(chave)
    expect(screen.getByText('Ligado')).toBeInTheDocument()
    fireEvent.click(botao('Salvar'))
    await screen.findByText('Configuração guardada')
    expect(invokeMock).toHaveBeenCalledWith('salvar_config_limpeza_automatica', {
      config: { ativa: true, modo: 'so_aviso', limite_mb: 1000 },
    })
  })

  it('limite inválido bloqueia o Salvar e explica a faixa', async () => {
    await abrirAutomatica()
    const campo = screen.getByRole('textbox', { name: 'Avisar acima de (MB)' })
    fireEvent.change(campo, { target: { value: '50' } })
    expect(campo).toHaveAttribute('aria-invalid', 'true')
    expect(screen.getByText(/Use um número inteiro de 100 MB a 100.000 MB/)).toBeInTheDocument()
    expect(botao('Salvar')).toBeDisabled()
    fireEvent.change(campo, { target: { value: '2500' } })
    expect(botao('Salvar')).toBeEnabled()
  })

  it('recusa do backend aparece e não mostra "guardada"', async () => {
    invokeMock.mockImplementation(responderLimpeza({}, { salvar_config_limpeza_automatica: 'Limite fora da faixa.' }))
    render(<Limpeza />)
    fireEvent.click(screen.getByRole('tab', { name: 'Automática' }))
    fireEvent.click(await screen.findByRole('switch', { name: 'Aviso semanal' }))
    fireEvent.click(botao('Salvar'))
    expect(await screen.findByRole('alert')).toHaveTextContent('Limite fora da faixa.')
    expect(screen.queryByText('Configuração guardada')).not.toBeInTheDocument()
  })
})

describe('Limpeza: progresso real da execução', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  async function comecarLimpeza() {
    let terminar: (v: unknown) => void = () => {}
    await abrir()
    const base = responderLimpeza()
    invokeMock.mockImplementation(async (comando: string, args?: unknown) =>
      comando === 'executar_limpeza' ? new Promise(r => (terminar = r)) : base(comando, args),
    )
    fireEvent.click(botao('Mover para a lixeira'))
    const caixa = screen.getByRole('dialog')
    fireEvent.click(within(caixa).getByRole('button', { name: 'Mover para a lixeira' }))
    await screen.findByRole('heading', { name: 'Trabalhando…' })
    return { terminar: (v: unknown) => terminar(v) }
  }

  const emitir = (payload: unknown) => act(() => ouvintes.get('limpeza-progresso')?.({ payload }))

  it('sem aviso do backend a barra é indeterminada, com o cronômetro', async () => {
    await comecarLimpeza()
    expect(screen.getByRole('progressbar', { name: 'Trabalhando' })).not.toHaveAttribute('aria-valuenow')
    expect(screen.getByRole('timer', { name: 'Tempo decorrido' })).toBeInTheDocument()
  })

  it('mostra a porcentagem e "X de Y itens" a cada aviso, também em texto', async () => {
    await comecarLimpeza()
    emitir({ feitos: 0, total: 8, bytes: 0 })
    expect(screen.getByRole('progressbar', { name: 'Trabalhando' })).toHaveAttribute('aria-valuenow', '0')
    expect(screen.getByText('0 de 8 itens')).toBeInTheDocument()

    emitir({ feitos: 3, total: 8, bytes: 12_340_000 })
    const barraTrab = screen.getByRole('progressbar', { name: 'Trabalhando' })
    expect(barraTrab).toHaveAttribute('aria-valuenow', '37')
    expect(barraTrab).toHaveAttribute('aria-valuetext', '3 de 8 itens, 37%')
    expect(screen.getByText('3 de 8 itens')).toBeInTheDocument()
    expect(screen.getByText(/· 37%/)).toBeInTheDocument()
    expect(screen.getByText('12,3 MB liberados até agora')).toBeInTheDocument()

    emitir({ feitos: 8, total: 8, bytes: 33_000_000 })
    expect(screen.getByRole('progressbar', { name: 'Trabalhando' })).toHaveAttribute('aria-valuenow', '100')
    expect(screen.getByText('8 de 8 itens')).toBeInTheDocument()
  })

  it('ignora aviso malformado e, ao terminar, mostra o resultado e para de ouvir', async () => {
    const { terminar } = await comecarLimpeza()
    emitir({ feitos: 5, total: 0, bytes: 1 })
    emitir('lixo')
    expect(screen.getByRole('progressbar', { name: 'Trabalhando' })).not.toHaveAttribute('aria-valuenow')
    await act(async () => terminar(RESULTADO_MOVER))
    expect(screen.queryByRole('heading', { name: 'Trabalhando…' })).not.toBeInTheDocument()
    await waitFor(() => expect(ouvintes.has('limpeza-progresso')).toBe(false))
  })
})
