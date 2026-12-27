import { describe, it, expect } from 'vitest'
// @ts-expect-error sem @types/node no projeto (mesmo caso do vite.config.ts); o ?raw do Vite entrega o CSS vazio no Vitest
import { readFileSync, readdirSync } from 'node:fs'
import { theme } from './theme'

// O Vitest roda na raiz do projeto
const css: string = readFileSync('src/styles/globals.css', 'utf8')
const { primitivos, escuro, claro } = theme.colors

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

const marcaClaro = ":root[data-tema='claro'] {"
const primitivosCss = css.slice(0, css.indexOf(marcaClaro))

// Valor hex de uma variável semântica (--c-*), resolvendo o var(--p-*) para o primitivo.
// O tema escuro fica antes do bloco do claro; o claro vai até o fecha-chaves.
function papel(tema: 'escuro' | 'claro', nome: string) {
  const trecho = tema === 'claro' ? css.slice(css.indexOf(marcaClaro)).split('}')[0] ?? '' : primitivosCss
  const ref = new RegExp(`--c-${nome}: var\\(--p-([a-z0-9-]+)\\);`).exec(trecho)?.[1]
  return ref ? new RegExp(`--p-${ref}: (#[0-9A-Fa-f]{6});`).exec(primitivosCss)?.[1] : undefined
}

describe('tokens de tema x globals.css', () => {
  it.each(Object.entries(primitivos))('primitivo: %s', (chave, valor) => {
    expect(new RegExp(`--p-${chave}: ${valor};`, 'i').test(css)).toBe(true)
  })
  it.each(Object.entries(escuro))('escuro: %s', (chave, valor) => {
    expect(papel('escuro', chave)?.toUpperCase()).toBe(valor.toUpperCase())
  })
  it.each(Object.entries(claro))('claro: %s', (chave, valor) => {
    expect(papel('claro', chave)?.toUpperCase()).toBe(valor.toUpperCase())
  })
})

describe('direção Instrumento (D-074)', () => {
  it('fontes locais, sem CDN, sem Anton e sem o lima', () => {
    expect(css).not.toMatch(/googleapis|gstatic|@import|Anton|Sora|JetBrains|C6F432/i)
    expect(css).toContain("--font-body: 'IBM Plex Sans'")
    expect(css).toContain("--font-mono: 'IBM Plex Mono'")
    expect(css.match(/@font-face/g)).toHaveLength(5)
  })
  it('cada arquivo de fonte do @font-face existe', () => {
    for (const [, arquivo] of css.matchAll(/url\('\.\.\/(assets\/fonts\/[^']+)'\)/g)) {
      expect(() => readFileSync(`src/${arquivo}`)).not.toThrow()
    }
  })
})

describe('contraste (RN19)', () => {
  it.each([
    ['escuro', escuro],
    ['claro', claro],
  ])('texto, atenção e crítico passam em 4,5:1 nos fundos do tema %s', (_nome, t) => {
    for (const fundo of [t.bg, t.side, t.surface, t.surface2]) {
      for (const cor of [t.text, t.text2, t.text3, t.warn, t.crit]) {
        expect(contraste(cor, fundo)).toBeGreaterThanOrEqual(4.5)
      }
    }
    expect(contraste(t.warn, t.warnbg)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(t.crit, t.critbg)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(t.onbtn, t.btn)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(t.text, t.warnbg)).toBeGreaterThanOrEqual(4.5)
  })

  it.each([
    ['escuro', escuro],
    ['claro', claro],
  ])('borda dos controles e série do gráfico passam em 3:1 sobre o card no tema %s', (_nome, t) => {
    expect(contraste(t.ctl, t.surface)).toBeGreaterThanOrEqual(3)
    expect(contraste(t.lv0, t.surface)).toBeGreaterThanOrEqual(3)
  })
})

// Mistura como o `color-mix(in srgb, sel N%, superfície)` do CSS
const misturar = (a: string, b: string, parteA: number) => {
  const canal = (i: number) => Math.round(parseInt(a.slice(i, i + 2), 16) * parteA + parseInt(b.slice(i, i + 2), 16) * (1 - parteA))
  return '#' + [1, 3, 5].map((i) => canal(i).toString(16).padStart(2, '0')).join('')
}

describe('acento de seleção (D-094)', () => {
  const casos = [
    { nome: 'escuro', t: escuro, selbg: misturar(escuro.sel, primitivos['gr-900'], 0.14), sobre: 8.9, texto: 9.6 },
    { nome: 'claro', t: claro, selbg: misturar(claro.sel, primitivos['pa-50'], 0.1), sobre: 6.3, texto: 6.3 },
  ]
  it.each(casos)('tema $nome: contraste do mockup e do fundo tingido', ({ t, selbg, sobre, texto }) => {
    // Números do mockup otimizacoes-menu-2026-12-27 (variação B)
    expect(contraste(t.sel, t.surface)).toBeCloseTo(sobre, 0)
    expect(contraste(t.onsel, t.sel)).toBeCloseTo(texto, 0)
    // Ícone e linha do acento valem 3:1 sobre o fundo tingido; o texto da aba ativa, 4,5:1
    expect(contraste(t.sel, selbg)).toBeGreaterThanOrEqual(3)
    expect(contraste(t.text, selbg)).toBeGreaterThanOrEqual(4.5)
    expect(contraste(t.sel, t.bg)).toBeGreaterThanOrEqual(3)
  })
  it('o CSS mistura o acento com a superfície nas proporções do mockup', () => {
    expect(css).toContain('--c-selbg: color-mix(in srgb, var(--p-sel-d) 14%, var(--p-gr-900));')
    expect(css).toContain('--c-selbg: color-mix(in srgb, var(--p-sel-l) 10%, var(--p-pa-50));')
  })
})

describe('CSS de tela usa só tokens', () => {
  // Hex fixo em `color:` some do tema: sobre --accent (botão escuro no claro) fica ilegível
  const arquivos = (readdirSync('src', { recursive: true }) as string[]).filter((f) => f.endsWith('.module.css'))

  it('encontra os CSS Modules', () => {
    expect(arquivos.length).toBeGreaterThan(0)
  })
  it.each(arquivos)('%s: color sem hex fixo', (arquivo) => {
    const fixos = readFileSync(`src/${arquivo}`, 'utf8').match(/(?<![-\w])color:\s*#[0-9a-fA-F]{3,8}\b/g)
    expect(fixos ?? []).toEqual([])
  })
})
