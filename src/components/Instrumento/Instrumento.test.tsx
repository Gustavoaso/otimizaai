import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/react'
import { Segmentos, faixaDoSegmento, segmentosPreenchidos } from './Segmentos'
import { ChipEstado } from './ChipEstado'
import { Sparkline } from './Sparkline'

describe('Segmentos', () => {
  it('arredonda o preenchimento como o mockup: 47% de 20 = 9, 78% = 16, 82% de 50 = 41', () => {
    expect(segmentosPreenchidos(47, 20)).toBe(9)
    expect(segmentosPreenchidos(78, 20)).toBe(16)
    expect(segmentosPreenchidos(82, 50)).toBe(41)
  })
  it('limita entre 0 e o total e recusa valor inválido', () => {
    expect(segmentosPreenchidos(-5, 20)).toBe(0)
    expect(segmentosPreenchidos(150, 20)).toBe(20)
    expect(segmentosPreenchidos(Number.NaN, 20)).toBe(0)
  })
  it('neutro até 70%, atenção de 70% a 90% e crítico acima', () => {
    const faixas = Array.from({ length: 20 }, (_, i) => faixaDoSegmento(i, 20))
    expect(faixas.slice(0, 14).every((f) => f === 'neutro')).toBe(true)
    expect(faixas.slice(14, 18).every((f) => f === 'atencao')).toBe(true)
    expect(faixas.slice(18).every((f) => f === 'critico')).toBe(true)
  })
  it('desenha o total de segmentos e descreve o valor para leitor de tela', () => {
    render(<Segmentos pct={78} total={20} tamanho="linha" rotulo="RAM: 78%" />)
    const barra = screen.getByRole('img', { name: 'RAM: 78%' })
    expect(barra.querySelectorAll('i')).toHaveLength(20)
    expect([...barra.querySelectorAll('i')].filter((i) => i.className !== '')).toHaveLength(16)
  })
})

describe('ChipEstado', () => {
  it.each(['Normal', 'Atenção', 'Crítico', 'Indisponível'])('"%s" aparece como texto, junto do ícone', (texto) => {
    const { container } = render(<ChipEstado nivel="ok" texto={texto} />)
    expect(screen.getByText(texto)).toBeVisible()
    expect(container.querySelector('svg')).toHaveAttribute('aria-hidden', 'true')
  })
  it('cada nível tem um ícone diferente (estado nunca só por cor)', () => {
    const forma = (nivel: 'ok' | 'warn' | 'crit' | 'neutro') => {
      const { container, unmount } = render(<ChipEstado nivel={nivel} texto="x" />)
      const html = container.querySelector('svg')?.innerHTML
      unmount()
      return html
    }
    expect(new Set([forma('ok'), forma('warn'), forma('crit'), forma('neutro')]).size).toBe(4)
  })
})

describe('Sparkline', () => {
  it('desenha a linha, interrompe nos buracos e marca a ponta', () => {
    const { container } = render(<Sparkline dados={[10, 20, null, 30, 40]} maximo={100} />)
    const linha = container.querySelectorAll('path')[1]?.getAttribute('d') ?? ''
    expect(linha.match(/M/g)).toHaveLength(2)
    expect(container.querySelector('i')).not.toBeNull()
  })
  it('sem ponto na ponta (última coleta falhou) não marca a ponta', () => {
    const { container } = render(<Sparkline dados={[10, 20, null]} maximo={100} />)
    expect(container.querySelector('i')).toBeNull()
  })
  it('com menos de 2 pontos, ou sem escala, não desenha curva', () => {
    expect(render(<Sparkline dados={[10]} maximo={100} />).container.querySelector('path')).toBeNull()
    expect(render(<Sparkline dados={[10, 20]} maximo={0} />).container.querySelector('path')).toBeNull()
  })
})
