import { describe, it, expect } from 'vitest'
import {
  agruparResultados,
  ativosPrevistos,
  formatarDiferenca,
  formatarMb,
  formatarMemoria,
  mensagemDe,
  mudancasPendentes,
  perfilTeveFalha,
  podeDesfazerPerfil,
  tempoRelativo,
  type AppInicio,
  type ItemResultadoRam,
  type ResultadoPerfil,
} from './otimizacoes'
import { RESULTADO_FECHAMENTO, RESULTADO_PERFIL_FALHOU, RESULTADO_PERFIL_OK } from '../testes/otimizacoes-simulado'

const app = (id: string, ativo: boolean): AppInicio => ({ id, nome: id, comando: `${id}.exe`, origem: 'Registro do usuário', ativo })

describe('formatação', () => {
  it('memória em GB com uma casa a partir de 1 GB e em MB abaixo', () => {
    expect(formatarMemoria(4_800_000_000)).toBe('4,8 GB')
    expect(formatarMemoria(620_000_000)).toBe('620 MB')
    expect(formatarMemoria(0)).toBe('0 MB')
    expect(formatarMb(2_140_000_000)).toBe('2.140 MB')
  })

  it('diferença assinada, inclusive quando a RAM livre diminui', () => {
    expect(formatarDiferenca(4_800_000_000, 6_100_000_000)).toBe('+1,3 GB')
    expect(formatarDiferenca(6_000_000_000, 5_000_000_000)).toBe('-1,0 GB')
    expect(formatarDiferenca(1_000_000_000, 1_000_000_000)).toBe('+0 MB')
  })

  it('tempo relativo; relógio adiantado vira "agora"', () => {
    expect(tempoRelativo(1000, 1030)).toBe('agora')
    expect(tempoRelativo(1000, 1000 + 5 * 60)).toBe('há 5 min')
    expect(tempoRelativo(1000, 1000 + 3 * 3600)).toBe('há 3 h')
    expect(tempoRelativo(1000, 1000 + 86_400)).toBe('há 1 dia')
    expect(tempoRelativo(1000, 1000 + 2 * 86_400)).toBe('há 2 dias')
    expect(tempoRelativo(5000, 1000)).toBe('agora')
  })

  it('só aceita texto como mensagem de erro', () => {
    expect(mensagemDe('Falhou aqui')).toBe('Falhou aqui')
    for (const ruim of ['', null, undefined, 42, new Error('x'), {}]) {
      expect(mensagemDe(ruim)).toBe('Não foi possível concluir. Tente de novo.')
    }
  })
})

describe('apps de inicialização', () => {
  const apps = [app('A', true), app('B', true), app('C', false)]

  it('só vira mudança o que difere do estado atual', () => {
    const marcas = new Map([['A', false], ['B', true], ['C', true]])
    expect(mudancasPendentes(apps, marcas)).toEqual([{ id: 'A', ligar: false }, { id: 'C', ligar: true }])
    expect(mudancasPendentes(apps, new Map())).toEqual([])
    expect(mudancasPendentes(apps, new Map([['inexistente', false]]))).toEqual([])
  })

  it('previsão de apps ativos nunca fica negativa', () => {
    expect(ativosPrevistos(14, [{ id: 'A', ligar: false }, { id: 'B', ligar: false }, { id: 'C', ligar: true }])).toBe(13)
    expect(ativosPrevistos(1, [{ id: 'A', ligar: false }, { id: 'B', ligar: false }])).toBe(0)
    expect(ativosPrevistos(3, [])).toBe(3)
  })
})

describe('perfil', () => {
  it('oferece o Desfazer do lote quando um item falhou sem registro_id (o registro fica pendente)', () => {
    expect(RESULTADO_PERFIL_FALHOU.itens[0]?.registro_id).toBeNull()
    expect(podeDesfazerPerfil(RESULTADO_PERFIL_FALHOU)).toBe(true)
    expect(perfilTeveFalha(RESULTADO_PERFIL_FALHOU)).toBe(true)
  })

  it('oferece o Desfazer quando algo foi aplicado e não oferece quando nada mudou', () => {
    expect(podeDesfazerPerfil(RESULTADO_PERFIL_OK)).toBe(true)
    expect(perfilTeveFalha(RESULTADO_PERFIL_OK)).toBe(false)
    const nada: ResultadoPerfil = {
      lote_id: 1,
      inicializacao: null,
      itens: [
        { item: { tipo: 'ajuste', ajuste: 'dicas' }, estado: 'ja_aplicado', motivo: null, registro_id: null },
        { item: { tipo: 'inicializacao' }, estado: 'sem_apps', motivo: null, registro_id: null },
      ],
    }
    expect(podeDesfazerPerfil(nada)).toBe(false)
  })

  it('falha dentro da inicialização também mantém o Desfazer', () => {
    const r: ResultadoPerfil = {
      lote_id: 1,
      itens: [],
      inicializacao: { lote_id: 1, antes: 3, depois: null, itens: [{ id: 'A', nome: 'A', ligar: false, estado: 'falhou', registro_id: null, motivo: 'x' }] },
    }
    expect(podeDesfazerPerfil(r)).toBe(true)
  })
})

describe('resultado do fechamento', () => {
  it('junta os processos de um programa em uma linha e guarda o Reabrir do primeiro', () => {
    const [chrome, discord, teams] = agruparResultados(RESULTADO_FECHAMENTO.itens)
    expect(chrome).toMatchObject({ nome: 'Google Chrome', processos: 2, fechados: 2, bytes: 2_140_000_000, estado: 'fechado', reabrirId: 1 })
    expect(discord).toMatchObject({ estado: 'fechado', reabrirId: 3 })
    expect(teams).toMatchObject({ estado: 'acesso_negado', fechados: 0, motivo: 'Acesso negado pelo Windows; continua aberto', reabrirId: null })
  })

  it('programa com parte dos processos fechada é "parcial"', () => {
    const base: ItemResultadoRam = { item_id: 1, pid: 1, nome: 'a', nome_exibicao: 'A', exe: null, bytes: 10, resultado: 'fechado', motivo: null, reabrir_id: 9 }
    const [p] = agruparResultados([base, { ...base, pid: 2, resultado: 'falhou', motivo: 'erro', reabrir_id: null }])
    expect(p).toMatchObject({ estado: 'parcial', fechados: 1, processos: 2, motivo: 'erro' })
    expect(agruparResultados([])).toEqual([])
  })

  it('mesmo nome com exe diferente não vira um programa só', () => {
    const base: ItemResultadoRam = { item_id: 1, pid: 1, nome: 'node.exe', nome_exibicao: 'node', exe: 'C:\\a\\node.exe', bytes: 10, resultado: 'fechado', motivo: null, reabrir_id: 1 }
    const programas = agruparResultados([base, { ...base, pid: 2, exe: 'C:\\b\\node.exe', reabrir_id: 2 }])
    expect(programas).toHaveLength(2)
    expect(programas.map(p => p.reabrirId)).toEqual([1, 2])
  })
})
