import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, renderHook, waitFor } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { useHistoricoLimpeza, useLimpeza } from './useLimpeza'
import { HISTORICO, RESULTADO_APAGAR, RESULTADO_DESFAZER, RESULTADO_MOVER, responderLimpeza } from '../testes/limpeza-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)

async function aberto(erros: Record<string, string> = {}) {
  invokeMock.mockImplementation(responderLimpeza({}, erros))
  const hook = renderHook(() => useLimpeza())
  await waitFor(() => expect(hook.result.current.fase.tipo).not.toBe('analisando'))
  return hook
}

describe('useLimpeza', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(() => vi.clearAllMocks())

  it('começa analisando e termina com o plano e só os itens de confiança alta marcados', async () => {
    invokeMock.mockImplementation(responderLimpeza())
    const { result } = renderHook(() => useLimpeza())
    expect(result.current.fase.tipo).toBe('analisando')
    await waitFor(() => expect(result.current.fase.tipo).toBe('sugestoes'))
    expect([...result.current.selecionados].sort()).toEqual([1, 2, 3])
  })

  it('falha da análise vira erro com a mensagem do backend e Tentar de novo analisa outra vez', async () => {
    const { result } = await aberto({ gerar_plano_limpeza: 'Sem acesso ao disco.' })
    expect(result.current.fase).toEqual({ tipo: 'erro', mensagem: 'Sem acesso ao disco.' })
    invokeMock.mockImplementation(responderLimpeza())
    await act(() => result.current.analisar())
    expect(result.current.fase.tipo).toBe('sugestoes')
    expect(chamadas('gerar_plano_limpeza')).toHaveLength(2)
  })

  it('alterna item e categoria; a lixeira do sistema não entra na marcação', async () => {
    const { result } = await aberto()
    act(() => result.current.alternarItem(4))
    expect(result.current.selecionados.has(4)).toBe(true)
    act(() => result.current.alternarItem(4))
    expect(result.current.selecionados.has(4)).toBe(false)
    act(() => result.current.marcarCategoria('instaladores', true))
    expect(result.current.selecionados.has(5)).toBe(true)
    act(() => result.current.marcarCategoria('lixeira_sistema', true))
    expect(result.current.selecionados.has(6)).toBe(false)
    act(() => result.current.marcarCategoria('temporarios_usuario', false))
    expect(result.current.selecionados.has(1)).toBe(false)
  })

  it('mover manda só os ids marcados e mostra o resultado', async () => {
    const { result } = await aberto()
    await act(() => result.current.moverParaLixeira())
    expect(invokeMock).toHaveBeenCalledWith('executar_limpeza', { ids: [1, 2, 3] })
    expect(result.current.fase).toEqual({ tipo: 'resultado', modo: 'mover', resultado: RESULTADO_MOVER })
  })

  it('erro ao mover volta para a lista, com o texto do backend, sem perder a marcação', async () => {
    const { result } = await aberto({ executar_limpeza: 'Já existe uma limpeza em andamento.' })
    await act(() => result.current.moverParaLixeira())
    expect(result.current.fase.tipo).toBe('sugestoes')
    expect(result.current.erroAcao).toBe('Já existe uma limpeza em andamento.')
    expect(result.current.selecionados.size).toBe(3)
  })

  it('apagar de vez manda os ids e confirmado: true', async () => {
    const { result } = await aberto()
    await act(() => result.current.apagarDeVez([6]))
    expect(invokeMock).toHaveBeenCalledWith('apagar_de_vez_limpeza', { ids: [6], confirmado: true })
    expect(result.current.fase).toEqual({ tipo: 'resultado', modo: 'apagar', resultado: RESULTADO_APAGAR })
  })

  it('desfazer usa o limpezaId (camelCase, como o Tauri espera) e mostra o que voltou', async () => {
    const { result } = await aberto()
    await act(() => result.current.desfazer(7))
    expect(invokeMock).toHaveBeenCalledWith('desfazer_limpeza', { limpezaId: 7 })
    expect(result.current.fase).toEqual({ tipo: 'desfeito', resultado: RESULTADO_DESFAZER })
  })

  it('com uma limpeza em andamento, Desfazer é ignorado e a tela não volta a "executando" por erro de outra ação', async () => {
    const { result } = await aberto()
    const base = responderLimpeza()
    let soltar: (v: unknown) => void = () => {}
    invokeMock.mockImplementation((cmd, args) =>
      cmd === 'executar_limpeza' ? new Promise(r => (soltar = r)) : base(cmd, args),
    )
    let andamento: Promise<void> = Promise.resolve()
    act(() => {
      andamento = result.current.moverParaLixeira()
    })
    expect(result.current.fase.tipo).toBe('executando')
    await act(() => result.current.desfazer(7))
    expect(chamadas('desfazer_limpeza')).toHaveLength(0)
    expect(result.current.erroAcao).toBeNull()
    await act(async () => {
      soltar(RESULTADO_MOVER)
      await andamento
    })
    expect(result.current.fase).toEqual({ tipo: 'resultado', modo: 'mover', resultado: RESULTADO_MOVER })
    // terminou: uma nova ação volta a funcionar
    await act(() => result.current.desfazer(7))
    expect(chamadas('desfazer_limpeza')).toHaveLength(1)
  })

  it('resposta que chega depois de a tela fechar não muda nada', async () => {
    let soltar: (v: unknown) => void = () => {}
    invokeMock.mockImplementation(() => new Promise(r => (soltar = r)))
    const { result, unmount } = renderHook(() => useLimpeza())
    unmount()
    soltar({})
    expect(result.current.fase.tipo).toBe('analisando')
  })
})

describe('useHistoricoLimpeza', () => {
  beforeEach(() => vi.clearAllMocks())

  it('carrega o registro e recarrega quando a versão muda', async () => {
    invokeMock.mockImplementation(responderLimpeza({ get_historico_limpeza: HISTORICO }))
    const { result, rerender } = renderHook(({ v }) => useHistoricoLimpeza(v), { initialProps: { v: 'a' } })
    expect(result.current.tipo).toBe('carregando')
    await waitFor(() => expect(result.current).toEqual({ tipo: 'pronto', registros: HISTORICO }))
    rerender({ v: 'b' })
    await waitFor(() => expect(chamadas('get_historico_limpeza')).toHaveLength(2))
  })

  it('erro do backend vira estado de erro', async () => {
    invokeMock.mockImplementation(responderLimpeza({}, { get_historico_limpeza: 'Não foi possível ler o histórico: x' }))
    const { result } = renderHook(() => useHistoricoLimpeza(0))
    await waitFor(() => expect(result.current).toEqual({ tipo: 'erro', mensagem: 'Não foi possível ler o histórico: x' }))
  })
})
