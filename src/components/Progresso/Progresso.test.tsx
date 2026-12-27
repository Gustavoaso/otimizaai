import { describe, it, expect, vi, afterEach } from 'vitest'
import { act, cleanup, render, screen } from '@testing-library/react'
// @ts-expect-error sem @types/node no projeto (mesmo caso de tokens/theme.test.ts)
import { readFileSync } from 'node:fs'
import { BarraIndeterminada, formatarTempo } from './BarraIndeterminada'
import { BarraDeterminada, porcentagem } from './BarraDeterminada'

afterEach(() => {
  cleanup()
  vi.useRealTimers()
})

describe('BarraIndeterminada', () => {
  it('com rótulo é uma barra de progresso sem valor (indeterminada)', () => {
    render(<BarraIndeterminada rotulo="Analisando" />)
    const barra = screen.getByRole('progressbar', { name: 'Analisando' })
    expect(barra).not.toHaveAttribute('aria-valuenow')
  })

  it('sem rótulo é só decoração, escondida do leitor de tela', () => {
    const { container } = render(<BarraIndeterminada />)
    expect(screen.queryByRole('progressbar')).not.toBeInTheDocument()
    expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true')
  })

  it('o texto do estado vai para aria-valuetext', () => {
    render(<BarraIndeterminada rotulo="Varredura" textoValor="Sem estimativa" solta />)
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuetext', 'Sem estimativa')
  })

  it('sem comTempo não mostra cronômetro', () => {
    render(<BarraIndeterminada rotulo="Analisando" />)
    expect(screen.queryByRole('timer')).not.toBeInTheDocument()
  })

  it('com comTempo o cronômetro conta os segundos e há o aviso de movimento reduzido', () => {
    vi.useFakeTimers()
    render(<BarraIndeterminada rotulo="Analisando" comTempo />)
    expect(screen.getByRole('timer', { name: 'Tempo decorrido' })).toHaveTextContent('00:00')
    act(() => {
      vi.advanceTimersByTime(65_000)
    })
    expect(screen.getByRole('timer', { name: 'Tempo decorrido' })).toHaveTextContent('01:05')
    expect(screen.getByText('Movimento reduzido: a barra pulsa devagar, sem se mover; o tempo segue contando.')).toBeInTheDocument()
  })

  it('para o cronômetro ao sair da tela', () => {
    vi.useFakeTimers()
    const { unmount } = render(<BarraIndeterminada comTempo />)
    unmount()
    expect(vi.getTimerCount()).toBe(0)
  })
})

describe('BarraDeterminada', () => {
  it('tem valor, largura em porcentagem e o texto "X de Y itens · NN%"', () => {
    render(<BarraDeterminada rotulo="Trabalhando" feitos={1} total={3} />)
    const barra = screen.getByRole('progressbar', { name: 'Trabalhando' })
    expect(barra).toHaveAttribute('aria-valuenow', '33')
    expect(barra.firstElementChild).toHaveStyle({ width: '33%' })
    expect(screen.getByText('1 de 3 itens')).toBeInTheDocument()
  })

  it.each([
    [0, 10, 0],
    [5, 10, 50],
    [10, 10, 100],
    [11, 10, 100],
    [-1, 10, 0],
    [1, 0, 0],
    [Number.NaN, 10, 0],
  ])('%s de %s vira %s%%', (feitos, total, esperado) => {
    expect(porcentagem(feitos, total)).toBe(esperado)
  })
})

describe('formatarTempo', () => {
  it.each([
    [0, '00:00'],
    [9, '00:09'],
    [59, '00:59'],
    [60, '01:00'],
    [3599, '59:59'],
    [3600, '60:00'],
    [12.9, '00:12'],
    [-5, '00:00'],
  ])('%s s vira %s', (segundos, esperado) => {
    expect(formatarTempo(segundos)).toBe(esperado)
  })
})

// O jsdom não aplica CSS de módulo: lê o arquivo para provar o desenho do mockup (variação B)
const css: string = readFileSync('src/components/Progresso/Progresso.module.css', 'utf8')

describe('Progresso: CSS do mockup', () => {
  it('trecho de 38% correndo com transform, 1,5 s e a curva do mockup', () => {
    expect(css).toMatch(/\.barra > i \{[^}]*width: 38%/)
    expect(css).toMatch(/animation: correrBarra 1\.5s cubic-bezier\(0\.65, 0, 0\.35, 1\) infinite/)
    expect(css).toMatch(/@keyframes correrBarra \{\s*from \{ transform: translateX\(-100%\); \}\s*to \{ transform: translateX\(265%\); \}/)
    expect(css).toMatch(/\.barra \{[^}]*max-width: 420px[^}]*height: 8px/)
  })
  it('acento de seleção no trecho e hachura (não só cor)', () => {
    expect(css).toMatch(/\.barra > i \{[^}]*background-color: var\(--c-sel\)/)
    expect(css).toMatch(/repeating-linear-gradient\(135deg/)
  })
  it('movimento reduzido: barra cheia hachurada que só pulsa a opacidade (sem deslocamento) e o ícone para de girar', () => {
    expect(css).toMatch(/prefers-reduced-motion: reduce\) \{\s*\.barra > i \{\s*animation: pulsar 2s ease-in-out infinite;\s*width: 100%;/)
    expect(css).toMatch(/@keyframes pulsar \{\s*0%, 100% \{ opacity: 1; \}\s*50% \{ opacity: 0\.35; \}\s*\}/)
    expect(css).not.toMatch(/prefers-reduced-motion[\s\S]*translate/)
    expect(css).toMatch(/\.girar \{\s*animation: none;/)
  })
  it('o ícone que gira dá uma volta por segundo', () => {
    expect(css).toMatch(/\.girar \{\s*animation: girar 1s linear infinite;/)
  })
})
