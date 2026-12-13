import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, render, screen, waitFor, fireEvent } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { ProvedorExplorar } from './ProvedorExplorar'
import { useExplorar } from './explorar'
import {
  ATALHOS,
  FIM_CANCELADA,
  FIM_CONCLUIDA,
  NIVEL_JOGOS,
  NIVEL_RAIZ,
  PROGRESSO,
  RECENTES,
  criarEventos,
  responderExplorar,
} from '../testes/explorar-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const openMock = vi.mocked(open)

// Mostra o estado do provedor como texto e expõe cada ação como botão
function Sonda() {
  const e = useExplorar()
  return (
    <div>
      <p>fase={e.fase.tipo}</p>
      <p>atalhos={e.atalhos.length} recentes={e.recentes.length}</p>
      <p>acao={e.erroAcao ?? 'nenhum'}</p>
      {e.fase.tipo === 'varrendo' && <p>percentual={String(e.fase.progresso?.percentual)} retomada={String(e.fase.retomada)}</p>}
      {e.fase.tipo === 'resultado' && <p>nivel={e.fase.nivel.nome} fim={e.fase.fim.estado} pct={String(e.fase.percentual)}</p>}
      {e.fase.tipo === 'erro' && <p>erro={e.fase.erro.tipo}:{e.fase.erro.mensagem}</p>}
      <button onClick={() => void e.analisar('/casa/demo')}>analisar</button>
      <button onClick={() => void e.escolherPasta()}>escolher</button>
      <button onClick={e.cancelar}>cancelar</button>
      <button onClick={() => void e.continuar()}>continuar</button>
      <button onClick={() => void e.abrirPasta(1)}>abrir</button>
      <button onClick={e.voltarAoInicio}>voltar</button>
      <button onClick={() => void e.mostrarNoExplorador(1)}>mostrar</button>
      <button onClick={() => void e.abrirAjustesPrivacidade()}>ajustes</button>
    </div>
  )
}

const chamadas = (nome: string) => invokeMock.mock.calls.filter(([comando]) => comando === nome)
const clicar = (nome: string) => fireEvent.click(screen.getByRole('button', { name: nome }))

describe('ProvedorExplorar', () => {
  let eventos: ReturnType<typeof criarEventos>

  beforeEach(() => {
    eventos = criarEventos()
    vi.mocked(listen).mockImplementation(eventos.listenSimulado)
    invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_RAIZ }))
    render(<Sonda />, { wrapper: ProvedorExplorar })
  })

  afterEach(() => {
    cleanup()
    vi.clearAllMocks()
  })

  it('começa no início, com atalhos e recentes carregados', async () => {
    await screen.findByText(`atalhos=${ATALHOS.length} recentes=${RECENTES.length}`)
    expect(screen.getByText('fase=inicio')).toBeInTheDocument()
  })

  it('segue sem atalhos nem recentes quando os commands falham', async () => {
    cleanup()
    invokeMock.mockImplementation(
      responderExplorar({
        get_atalhos_explorar: () => Promise.reject('falhou'),
        get_recentes_explorar: () => Promise.reject('falhou'),
      }),
    )
    render(<Sonda />, { wrapper: ProvedorExplorar })
    await waitFor(() => expect(chamadas('get_recentes_explorar')).toHaveLength(2))
    expect(screen.getByText('atalhos=0 recentes=0')).toBeInTheDocument()
  })

  it('analisar entra em varrendo, recebe progresso e vai ao resultado quando termina', async () => {
    clicar('analisar')
    expect(await screen.findByText('fase=varrendo')).toBeInTheDocument()
    expect(chamadas('iniciar_varredura')[0]?.[1]).toEqual({ caminho: '/casa/demo' })

    await eventos.emitir('explorar-progresso', PROGRESSO)
    expect(screen.getByText('percentual=41 retomada=false')).toBeInTheDocument()

    await eventos.emitir('explorar-fim', FIM_CONCLUIDA)
    expect(await screen.findByText('nivel=demo fim=concluida pct=41')).toBeInTheDocument()
    expect(chamadas('explorar_nivel')[0]?.[1]).toEqual({ id: 0 })
    // Varredura concluída entra nos recentes: a lista é lida de novo
    await waitFor(() => expect(chamadas('get_recentes_explorar')).toHaveLength(2))
  })

  it('varredura cancelada mostra o resultado parcial e não atualiza os recentes', async () => {
    clicar('analisar')
    await screen.findByText('fase=varrendo')
    await eventos.emitir('explorar-fim', FIM_CANCELADA)
    expect(await screen.findByText('nivel=demo fim=cancelada pct=null')).toBeInTheDocument()
    expect(chamadas('get_recentes_explorar')).toHaveLength(1)
  })

  it('varredura que falhou vira erro com a mensagem do Rust', async () => {
    clicar('analisar')
    await screen.findByText('fase=varrendo')
    await eventos.emitir('explorar-fim', { ...FIM_CONCLUIDA, estado: 'falhou', mensagem: 'Disco desconectado.' })
    expect(await screen.findByText('erro=leitura:Disco desconectado.')).toBeInTheDocument()
  })

  it('ignora o fim da varredura quando não há varredura em andamento', async () => {
    await eventos.emitir('explorar-fim', FIM_CONCLUIDA)
    expect(screen.getByText('fase=inicio')).toBeInTheDocument()
    expect(chamadas('explorar_nivel')).toHaveLength(0)
  })

  it('recusa de nuvem devolvida pelo Rust vira erro do tipo nuvem', async () => {
    const recusa = { tipo: 'nuvem', mensagem: 'É uma pasta de nuvem.', caminho: '/casa/demo/OneDrive' }
    invokeMock.mockImplementation(responderExplorar({ iniciar_varredura: () => Promise.reject(recusa) }))
    clicar('analisar')
    expect(await screen.findByText('erro=nuvem:É uma pasta de nuvem.')).toBeInTheDocument()
  })

  it('erro em texto puro vira erro de leitura', async () => {
    invokeMock.mockImplementation(responderExplorar({ iniciar_varredura: () => Promise.reject('quebrou') }))
    clicar('analisar')
    expect(await screen.findByText('erro=leitura:quebrou')).toBeInTheDocument()
  })

  it('escolherPasta varre a pasta escolhida e não faz nada se o seletor for fechado', async () => {
    openMock.mockResolvedValueOnce('/casa/demo/Downloads')
    clicar('escolher')
    expect(await screen.findByText('fase=varrendo')).toBeInTheDocument()
    expect(chamadas('iniciar_varredura')[0]?.[1]).toEqual({ caminho: '/casa/demo/Downloads' })

    clicar('voltar')
    openMock.mockResolvedValueOnce(null)
    clicar('escolher')
    await waitFor(() => expect(openMock).toHaveBeenCalledTimes(2))
    expect(screen.getByText('fase=inicio')).toBeInTheDocument()
    expect(chamadas('iniciar_varredura')).toHaveLength(1)
  })

  it('seletor de pastas que falha mostra a recusa', async () => {
    openMock.mockRejectedValueOnce(new Error('sem seletor'))
    clicar('escolher')
    expect(await screen.findByText('acao=Não foi possível abrir o seletor de pastas.')).toBeInTheDocument()
  })

  it('cancelar chama o command e continuar retoma a varredura do resultado parcial', async () => {
    clicar('analisar')
    await screen.findByText('fase=varrendo')
    clicar('cancelar')
    expect(chamadas('cancelar_varredura')).toHaveLength(1)

    await eventos.emitir('explorar-fim', FIM_CANCELADA)
    await screen.findByText('fase=resultado')
    clicar('continuar')
    expect(await screen.findByText('percentual=undefined retomada=true')).toBeInTheDocument()
    expect(chamadas('continuar_varredura')).toHaveLength(1)
  })

  it('abrirPasta troca o nível; se falhar, mantém o resultado e mostra a recusa', async () => {
    clicar('analisar')
    await screen.findByText('fase=varrendo')
    await eventos.emitir('explorar-fim', FIM_CONCLUIDA)
    await screen.findByText('fase=resultado')

    invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_JOGOS }))
    clicar('abrir')
    expect(await screen.findByText(/nivel=Jogos/)).toBeInTheDocument()

    invokeMock.mockImplementation(responderExplorar({ explorar_nivel: () => Promise.reject('Pasta não encontrada.') }))
    clicar('abrir')
    expect(await screen.findByText('acao=Pasta não encontrada.')).toBeInTheDocument()
    expect(screen.getByText(/nivel=Jogos/)).toBeInTheDocument()
  })

  it('ações avulsas passam o id e mostram a recusa do Rust', async () => {
    clicar('mostrar')
    await waitFor(() => expect(chamadas('mostrar_no_explorador')[0]?.[1]).toEqual({ id: 1 }))

    invokeMock.mockImplementation(responderExplorar({ abrir_ajustes_privacidade: () => Promise.reject('Sem ajustes neste sistema.') }))
    clicar('ajustes')
    expect(await screen.findByText('acao=Sem ajustes neste sistema.')).toBeInTheDocument()
  })

  it('voltarAoInicio limpa a fase e a recusa', async () => {
    invokeMock.mockImplementation(responderExplorar({ iniciar_varredura: () => Promise.reject('quebrou') }))
    clicar('analisar')
    await screen.findByText('erro=leitura:quebrou')
    clicar('voltar')
    expect(screen.getByText('fase=inicio')).toBeInTheDocument()
  })
})
