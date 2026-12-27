import { describe, it, expect } from 'vitest'
// @ts-expect-error sem @types/node no projeto (mesmo caso de tokens/theme.test.ts)
import { readFileSync } from 'node:fs'

// O Vitest roda na raiz do projeto
const ler = (caminho: string): string => readFileSync(caminho, 'utf8')
const globais = ler('src/styles/globals.css')

describe('Movimento (D-094): tokens e movimento reduzido', () => {
  it('define os três tokens com os valores da decisão', () => {
    expect(globais).toContain('--mv-rapido: 140ms;')
    expect(globais).toContain('--mv-medio: 220ms;')
    expect(globais).toContain('--mv-curva: cubic-bezier(0.2, 0.8, 0.2, 1);')
  })

  it('zera animações e transições no movimento reduzido, de forma global', () => {
    const bloco = globais.slice(globais.indexOf('@media (prefers-reduced-motion: reduce)'))
    expect(bloco).toContain('animation-duration: 1ms !important;')
    expect(bloco).toContain('transition-duration: 1ms !important;')
    expect(bloco).toMatch(/\*,\s*\*::before,\s*\*::after/)
  })

  it('limita a cascata de listas a 120 ms (30 ms por item)', () => {
    const atrasos = [...globais.matchAll(/\.mv-cascata > [^{]+\{ animation-delay: (\d+)ms; \}/g)].map(m => Number(m[1]))
    expect(atrasos).toEqual([30, 60, 90, 120])
    expect(Math.max(...atrasos)).toBeLessThanOrEqual(120)
    expect(globais).toContain('.mv-cascata > :nth-child(n + 5) { animation-delay: 120ms; }')
  })

  it('Abas e Progresso usam os tokens, sem duração fixa de 140/220 ms', () => {
    for (const arq of ['src/components/Abas/Abas.module.css', 'src/components/Progresso/Progresso.module.css']) {
      const css = ler(arq)
      expect(css).not.toMatch(/\b(140|220)ms\b/)
      expect(css).toContain('prefers-reduced-motion: reduce')
    }
    expect(ler('src/components/Abas/Abas.module.css')).toContain('var(--mv-medio)')
  })

  it('interruptores deslizam em --mv-medio e o botão em :active encolhe', () => {
    for (const arq of ['src/screens/Otimizacoes/Otimizacoes.module.css', 'src/screens/Limpeza/Limpeza.module.css']) {
      const css = ler(arq)
      expect(css).toMatch(/\.interruptor > i \{\s*transition: left var\(--mv-medio\)/)
      expect(css).toContain('transform: scale(0.97);')
    }
  })

  it('a Sidebar só ganha transição de cor, sem transform', () => {
    const css = ler('src/components/Sidebar/Sidebar.module.css')
    const bloco = css.slice(css.indexOf('/* Movimento (D-094)'))
    expect(bloco).toContain('color var(--mv-rapido)')
    expect(bloco).not.toContain('transform')
  })
})
