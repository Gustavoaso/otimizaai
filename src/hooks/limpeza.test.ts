import { describe, it, expect } from 'vitest'
import { agoraLocal, agruparPlano, formatarMb, lerLimiteMb, marcadosIniciais, podeMover } from './limpeza'
import { PLANO, PLANO_VAZIO } from '../testes/limpeza-simulado'

describe('formatarMb', () => {
  it.each([
    [0, '0 MB'],
    [12_340_000, '12,3 MB'],
    [1_234_500_000, '1.234,5 MB'],
    [1_000_000_000, '1.000 MB'],
    [30_000, '< 0,1 MB'],
  ])('%i bytes -> %s', (bytes, texto) => {
    expect(formatarMb(bytes)).toBe(texto)
  })
})

describe('agoraLocal', () => {
  it('manda dia da semana, hora, minuto e a data AAAAMMDD', () => {
    // 12/12/2026 é sábado
    expect(agoraLocal(new Date(2026, 11, 12, 10, 5))).toEqual({ dia_semana: 6, hora: 10, minuto: 5, data: 20261212 })
  })

  it('mês e dia de um dígito entram com zero à esquerda no número', () => {
    expect(agoraLocal(new Date(2027, 0, 3, 0, 0)).data).toBe(20270103)
  })
})

describe('lerLimiteMb', () => {
  it.each([['100', 100], ['1000', 1000], ['100000', 100000], [' 500 ', 500]])('aceita %s', (texto, valor) => {
    expect(lerLimiteMb(texto)).toBe(valor)
  })

  it.each([['99'], ['100001'], [''], ['abc'], ['10,5'], ['-200'], ['1e3']])('recusa "%s"', texto => {
    expect(lerLimiteMb(texto)).toBeNull()
  })
})

describe('plano', () => {
  it('agrupa na ordem da tela e ignora categoria sem itens', () => {
    const grupos = agruparPlano(PLANO)
    expect(grupos.map(g => g.id)).toEqual(['temporarios_usuario', 'cache_navegador', 'instaladores', 'lixeira_sistema'])
    expect(grupos[0]).toMatchObject({ bytes: 10_000_000, confianca: 'alta' })
    expect(agruparPlano(PLANO_VAZIO)).toEqual([])
  })

  it('só os pré-marcados (confiança alta) vêm marcados; a lixeira nunca entra', () => {
    expect([...marcadosIniciais(PLANO)].sort()).toEqual([1, 2, 3])
    expect(podeMover({ categoria: 'lixeira_sistema' })).toBe(false)
    const lixeiraMarcada = { ...PLANO, itens: PLANO.itens.map(i => ({ ...i, pre_marcado: true })) }
    expect(marcadosIniciais(lixeiraMarcada).has(6)).toBe(false)
  })
})
