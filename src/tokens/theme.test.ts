import { describe, it, expect } from 'vitest'
// @ts-expect-error sem @types/node no projeto (mesmo caso do vite.config.ts); o ?raw do Vite entrega o CSS vazio no Vitest
import { readFileSync } from 'node:fs'
import { theme } from './theme'

// O Vitest roda na raiz do projeto
const css: string = readFileSync('src/styles/globals.css', 'utf8')
const { escuro, claro, fixos } = theme.colors

const kebab = (chave: string) => chave.replace(/[A-Z]/g, (letra) => `-${letra.toLowerCase()}`)
const luz = (hex: string) => {
  const canal = (i: number) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * canal(1) + 0.7152 * canal(3) + 0.0722 * canal(5)
}
const contraste = (a: string, b: string) => {
  return (Math.max(luz(a), luz(b)) + 0.05) / (Math.min(luz(a), luz(b)) + 0.05)
}

// Valor de uma variável dentro do bloco do seletor dado
function variavel(seletor: string, nome: string) {
  const bloco = css.slice(css.indexOf(`${seletor} {`))
  return new RegExp(`--${nome}: (#[0-9A-Fa-f]{6});`).exec(bloco.slice(0, bloco.indexOf('}')))?.[1]
}

describe('tokens de tema x globals.css', () => {
  it.each(Object.entries(escuro))('escuro: %s', (chave, valor) => {
    expect(variavel(':root', kebab(chave))?.toUpperCase()).toBe(valor.toUpperCase())
  })
  it.each(Object.entries(claro))('claro: %s', (chave, valor) => {
    expect(variavel(":root[data-tema='claro']", kebab(chave))?.toUpperCase()).toBe(valor.toUpperCase())
  })
  it.each(Object.entries(fixos))('fixo nos dois temas: %s', (chave, valor) => {
    expect(variavel(':root', kebab(chave))?.toUpperCase()).toBe(valor.toUpperCase())
    expect(variavel(":root[data-tema='claro']", kebab(chave))).toBeUndefined()
  })
})

describe('contraste (RN19)', () => {
  it.each([
    ['escuro', escuro],
    ['claro', claro],
  ])('texto e cores de estado passam em 4,5:1 sobre o card no tema %s', (_nome, t) => {
    for (const cor of [t.textPrimary, t.textSecondary, t.ok, t.warn, t.crit, t.info]) {
      expect(contraste(cor, t.surface)).toBeGreaterThanOrEqual(4.5)
    }
    expect(contraste(t.textSecondary, t.bg)).toBeGreaterThanOrEqual(4.5)
  })

  it('a borda dos controles passa em 3:1 no tema claro (o escuro mantém o visual anterior)', () => {
    expect(contraste(claro.controlBorder, claro.surface)).toBeGreaterThanOrEqual(3)
  })

  it('o lima não serve de texto no claro, mas serve no card escuro fixo', () => {
    expect(contraste(fixos.accent, claro.surface)).toBeLessThan(3)
    expect(contraste(fixos.accent, fixos.heroBg)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(fixos.onAccent, fixos.accent)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(fixos.heroWarn, fixos.heroBg)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(fixos.heroCrit, fixos.heroBg)).toBeGreaterThanOrEqual(4.5)
  })
})
