import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { LiberarRam } from './LiberarRam'
import type { GrupoProcesso } from '../../hooks/otimizacoes'
import { FECHAMENTOS, LISTA_RAM, LISTA_RAM_SO_PROTEGIDOS, RESULTADO_FECHAMENTO, responderOtimizacoes } from '../../testes/otimizacoes-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)
const botao = (nome: string | RegExp) => screen.getByRole('button', { name: nome })

async function abrir(trocas: Record<string, unknown> = {}, erros: Record<string, string> = {}) {
  invokeMock.mockImplementation(responderOtimizacoes(trocas, erros))
  render(<LiberarRam />)
  await screen.findByRole('heading', { name: 'Por consumo de RAM' })
}

describe('Liberar RAM: lista', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('mostra "Lendo…", depois a RAM livre antes, nada marcado e o aviso fixo', async () => {
    invokeMock.mockImplementation(responderOtimizacoes())
    render(<LiberarRam />)
    expect(screen.getByRole('status')).toHaveTextContent('Lendo os programas abertos…')
    await screen.findByRole('heading', { name: 'Por consumo de RAM' })
    expect(screen.getByText('4,8 GB')).toBeInTheDocument()
    expect(screen.getByRole('note')).toHaveTextContent('Pode perder trabalho não salvo.')
    expect(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' })).not.toBeChecked()
    expect(botao('Fechar 0 programas')).toBeDisabled()
    expect(screen.getByText('2.140 MB')).toBeInTheDocument()
  })

  it('protegidos aparecem com cadeado e motivo em texto, sem caixa para marcar', async () => {
    await abrir()
    expect(screen.getByRole('heading', { name: 'Nunca fecho estes' })).toBeInTheDocument()
    expect(screen.getByText('Protegido: antivírus')).toBeInTheDocument()
    expect(screen.getByText('Protegido: o próprio app')).toBeInTheDocument()
    expect(screen.queryByRole('checkbox', { name: 'Marcar Microsoft Defender Antivirus' })).not.toBeInTheDocument()
    expect(screen.queryByRole('checkbox', { name: 'Marcar OtimizaAí' })).not.toBeInTheDocument()
  })

  it('marcar soma o consumo; a confirmação repete o aviso, começa em Cancelar e só fecha ao confirmar', async () => {
    await abrir()
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' }))
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Discord' }))
    expect(screen.getByRole('region', { name: 'Ação do Liberar RAM' })).toHaveTextContent('2 selecionados · 2.952 MB em uso')
    fireEvent.click(botao('Fechar 2 programas'))

    const caixa = screen.getByRole('dialog', { name: 'Fechar 2 programas?' })
    expect(within(caixa).getByRole('button', { name: 'Cancelar' })).toHaveFocus()
    expect(caixa).toHaveTextContent('Fechar processo não tem Desfazer')
    expect(caixa).toHaveTextContent('Pode perder trabalho não salvo')
    expect(chamadas('fechar_programas')).toHaveLength(0)
    fireEvent.click(within(caixa).getByRole('button', { name: 'Cancelar' }))
    expect(chamadas('fechar_programas')).toHaveLength(0)

    fireEvent.click(botao('Fechar 2 programas'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 2 programas' }))
    // Todos os PIDs do grupo do Chrome e o do Discord; nunca um protegido
    await waitFor(() => expect(chamadas('fechar_programas')).toEqual([['fechar_programas', { pids: [10, 11, 12, 20] }]]))
  })

  it('"Atualizar lista" lê de novo e limpa as marcas', async () => {
    await abrir()
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Discord' }))
    fireEvent.click(botao('Atualizar lista'))
    await screen.findByRole('heading', { name: 'Por consumo de RAM' })
    expect(chamadas('get_lista_ram')).toHaveLength(2)
    expect(screen.getByRole('checkbox', { name: 'Marcar Discord' })).not.toBeChecked()
  })

  it('sem programas elegíveis: explica por que está vazio', async () => {
    invokeMock.mockImplementation(responderOtimizacoes({ get_lista_ram: LISTA_RAM_SO_PROTEGIDOS }))
    render(<LiberarRam />)
    expect(await screen.findByRole('heading', { name: 'Nada para fechar agora' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Ação do Liberar RAM' })).not.toBeInTheDocument()
  })

  it('erro ao ler diz que nada mudou e "Tentar de novo" lê outra vez', async () => {
    invokeMock.mockImplementation(responderOtimizacoes({}, { get_lista_ram: 'O sistema recusou a leitura.' }))
    render(<LiberarRam />)
    expect(await screen.findByRole('alert')).toHaveTextContent('O sistema recusou a leitura. Nada foi fechado e nada foi alterado.')
    invokeMock.mockImplementation(responderOtimizacoes())
    fireEvent.click(botao('Tentar de novo'))
    await screen.findByRole('heading', { name: 'Por consumo de RAM' })
  })

  it('diagnóstico de memória só é lido quando pedido', async () => {
    await abrir()
    expect(chamadas('get_diagnostico_memoria')).toHaveLength(0)
    fireEvent.click(botao('Ver diagnóstico de memória'))
    expect(await screen.findByText('Em cache (não esvazio)')).toBeInTheDocument()
    expect(screen.getByText('11,2 GB / 16,0 GB')).toBeInTheDocument()
    expect(screen.getByText('3,1 GB')).toBeInTheDocument()
  })

  it('histórico de fechamentos de 30 dias abre sob demanda', async () => {
    await abrir({ get_historico_fechamentos: FECHAMENTOS })
    fireEvent.click(botao('Histórico (30 dias)'))
    expect(await screen.findByText('4,0 GB para 5,0 GB')).toBeInTheDocument()
  })
})

describe('Liberar RAM: fechar e resultado', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  async function fechar() {
    await abrir()
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
  }

  it('enquanto fecha mostra a fase do backend e o Cancelar indisponível', async () => {
    let terminar: (v: unknown) => void = () => undefined
    const base = responderOtimizacoes({ get_fase_ram: { fase: 'esperando', restantes_s: 2 } })
    invokeMock.mockImplementation(async c =>
      c === 'fechar_programas' ? new Promise(r => (terminar = r)) : base(c as string),
    )
    render(<LiberarRam />)
    await screen.findByRole('heading', { name: 'Por consumo de RAM' })
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))

    expect(await screen.findByRole('heading', { name: 'Medindo · não feche esta janela' })).toBeInTheDocument()
    expect(screen.getByText(/RAM livre medida antes: 4,8 GB/)).toBeInTheDocument()
    expect(screen.getByText(/Cancelar indisponível/)).toBeInTheDocument()
    expect(await screen.findByText(/2 s restantes/)).toBeInTheDocument()
    terminar(RESULTADO_FECHAMENTO)
    expect(await screen.findByRole('heading', { name: /Concluído/ })).toBeInTheDocument()
  })

  it('resultado: antes, depois medido, diferença, o que fechou e o que não, e a nota do Reabrir', async () => {
    await fechar()
    expect(await screen.findByRole('heading', { name: 'Concluído · 2 de 3 programas fechados' })).toBeInTheDocument()
    expect(screen.getByText('6,1 GB')).toBeInTheDocument()
    expect(screen.getByText('+1,3 GB')).toBeInTheDocument()
    expect(screen.getAllByText('Fechado')).toHaveLength(2)
    expect(screen.getByText('Não fechou')).toBeInTheDocument()
    expect(screen.getByText(/Acesso negado pelo Windows; continua aberto/)).toBeInTheDocument()
    expect(screen.getByText('Reabrir não devolve o trabalho perdido.')).toBeInTheDocument()
    // Reabrir só onde fechou
    expect(screen.queryByRole('button', { name: 'Reabrir Microsoft Teams' })).not.toBeInTheDocument()
  })

  it('Reabrir chama o backend com o item do primeiro processo e marca como reaberto', async () => {
    await fechar()
    fireEvent.click(await screen.findByRole('button', { name: 'Reabrir Google Chrome' }))
    await waitFor(() => expect(chamadas('reabrir_programa')).toEqual([['reabrir_programa', { itemId: 1 }]]))
    expect(await screen.findByText('Reaberto')).toBeInTheDocument()
  })

  it('falha ao reabrir mostra o motivo e deixa tentar de novo', async () => {
    await abrir({}, { reabrir_programa: 'Não encontrei o programa.' })
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Reabrir Google Chrome' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Não encontrei o programa.')
    expect(botao('Reabrir Google Chrome')).toBeEnabled()
  })

  it('segunda medição que falhou não vira número inventado', async () => {
    await abrir({ fechar_programas: { ...RESULTADO_FECHAMENTO, livre_depois: null } })
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
    expect(await screen.findByText('Não medido')).toBeInTheDocument()
    expect(screen.getByText(/o app não estima/)).toBeInTheDocument()
  })

  it('erro ao fechar volta para a lista com o aviso, uma vez só', async () => {
    await abrir({}, { fechar_programas: 'Já existe uma otimização em andamento. Espere terminar.' })
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Google Chrome' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(1))
    expect(screen.getByRole('alert')).toHaveTextContent('Já existe uma otimização em andamento.')
    expect(screen.getByRole('heading', { name: 'Por consumo de RAM' })).toBeInTheDocument()
  })

  it('Concluir lê a lista de novo', async () => {
    await fechar()
    fireEvent.click(await screen.findByRole('button', { name: 'Concluir' }))
    await screen.findByRole('heading', { name: 'Por consumo de RAM' })
    expect(chamadas('get_lista_ram')).toHaveLength(2)
  })
})

describe('Liberar RAM: identidade do grupo', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  const node = (exe: string, pids: number[], protegido: GrupoProcesso['protegido'] = null): GrupoProcesso => ({
    nome: 'node.exe', nome_exibicao: 'node', exe, pids, processos: pids.length, bytes: 100_000_000, protegido,
  })

  it('dois grupos de mesmo nome e exe diferente: marcar um envia só os PIDs dele', async () => {
    const lista = { ...LISTA_RAM, grupos: [node('C:\\a\\node.exe', [101, 102]), node('C:\\b\\node.exe', [201])] }
    await abrir({ get_lista_ram: lista })
    const [primeira, segunda] = screen.getAllByRole('checkbox', { name: 'Marcar node' })
    fireEvent.click(primeira as HTMLElement)
    expect(primeira).toBeChecked()
    expect(segunda).not.toBeChecked()
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
    await waitFor(() => expect(chamadas('fechar_programas')).toEqual([['fechar_programas', { pids: [101, 102] }]]))
  })

  it('grupo protegido com o mesmo nome e exe nunca tem PID enviado', async () => {
    const lista = { ...LISTA_RAM, grupos: [node('C:\\a\\node.exe', [101]), node('C:\\a\\node.exe', [999], 'sistema')] }
    await abrir({ get_lista_ram: lista })
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar node' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
    await waitFor(() => expect(chamadas('fechar_programas')).toEqual([['fechar_programas', { pids: [101] }]]))
  })

  it('desmontar durante o fechamento limpa o intervalo da fase', async () => {
    invokeMock.mockImplementation(async (comando: string) => {
      if (comando === 'fechar_programas') return new Promise(() => undefined)
      return responderOtimizacoes()(comando)
    })
    const limpar = vi.spyOn(globalThis, 'clearInterval')
    const { unmount } = render(<LiberarRam />)
    await screen.findByRole('heading', { name: 'Por consumo de RAM' })
    fireEvent.click(screen.getByRole('checkbox', { name: 'Marcar Discord' }))
    fireEvent.click(botao('Fechar 1 programa'))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Fechar 1 programa' }))
    await waitFor(() => expect(chamadas('fechar_programas')).toHaveLength(1))
    const antes = limpar.mock.calls.length
    unmount()
    expect(limpar.mock.calls.length).toBeGreaterThan(antes)
    limpar.mockRestore()
  })
})
