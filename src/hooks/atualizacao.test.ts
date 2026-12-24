import { describe, it, expect } from 'vitest'
import { aplicarEvento, compararVersoes, haVersaoNova, porcentagem, textoErro } from './atualizacao'

describe('compararVersoes', () => {
  it.each([
    ['0.1.0', '0.1.1', -1],
    ['0.1.1', '0.1.0', 1],
    ['1.0.0', '1.0.0', 0],
    ['0.9.0', '0.10.0', -1], // número, não texto
    ['v0.2.0', '0.2.0', 0],
    ['1.0.0-beta.1', '1.0.0', -1],
    ['1.0.0', '1.0.0-beta.1', 1],
    ['1.2.3+build5', '1.2.3', 0],
  ])('%s contra %s = %s', (a, b, esperado) => {
    expect(compararVersoes(a, b)).toBe(esperado)
  })

  it.each([[null], [undefined], [''], ['1.0'], ['abc'], [42], ['1.0.0.0'], ['-1.0.0']])('recusa %s', (ruim) => {
    expect(compararVersoes(ruim, '1.0.0')).toBeNull()
    expect(compararVersoes('1.0.0', ruim)).toBeNull()
  })
})

describe('haVersaoNova', () => {
  it('só uma versão estritamente maior conta', () => {
    expect(haVersaoNova('0.1.0', '0.2.0')).toBe(true)
    expect(haVersaoNova('0.2.0', '0.2.0')).toBe(false)
    expect(haVersaoNova('0.3.0', '0.2.0')).toBe(false)
  })
  it('versão inválida nunca vira atualização', () => {
    expect(haVersaoNova('0.1.0', 'latest')).toBe(false)
    expect(haVersaoNova(undefined, '1.0.0')).toBe(false)
    expect(haVersaoNova('0.1.0', null)).toBe(false)
  })
})

describe('progresso do download', () => {
  it('soma os blocos e chega a 100% no fim', () => {
    let p = aplicarEvento({ baixado: 0, total: null }, { event: 'Started', data: { contentLength: 200 } })
    expect(p).toEqual({ baixado: 0, total: 200 })
    p = aplicarEvento(p, { event: 'Progress', data: { chunkLength: 50 } })
    p = aplicarEvento(p, { event: 'Progress', data: { chunkLength: 50 } })
    expect(porcentagem(p.baixado, p.total)).toBe(50)
    p = aplicarEvento(p, { event: 'Finished' })
    expect(porcentagem(p.baixado, p.total)).toBe(100)
  })

  it('sem tamanho total não inventa porcentagem', () => {
    const p = aplicarEvento({ baixado: 0, total: null }, { event: 'Started', data: {} })
    expect(p.total).toBeNull()
    expect(porcentagem(10, p.total)).toBeNull()
    expect(porcentagem(10, 0)).toBeNull()
  })

  it('limita entre 0 e 100', () => {
    expect(porcentagem(300, 200)).toBe(100)
    expect(porcentagem(-5, 200)).toBe(0)
    expect(porcentagem(1, 3)).toBe(33)
  })
})

describe('textoErro', () => {
  it('traduz assinatura, tempo, rede e o resto', () => {
    expect(textoErro(new Error('the signature could not be verified'))).toContain('assinatura')
    expect(textoErro('request timed out')).toContain('a tempo')
    expect(textoErro('error sending request for url')).toContain('Sem conexão')
    expect(textoErro(undefined)).toContain('Tente de novo')
    expect(textoErro({ x: 1 })).toContain('Tente de novo')
  })
})
