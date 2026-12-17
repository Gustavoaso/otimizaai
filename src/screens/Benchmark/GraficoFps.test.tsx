import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { GraficoFps } from './GraficoFps'

describe('GraficoFps (RN25)', () => {
  it('sem amostra avisa que aguarda os primeiros quadros e não desenha', () => {
    render(<GraficoFps amostras={[]} />)
    expect(screen.getByText(/aguardando os primeiros quadros/)).toBeInTheDocument()
    expect(screen.queryByRole('img')).not.toBeInTheDocument()
  })

  it('uma amostra só: mostra o valor em texto e um ponto', () => {
    render(<GraficoFps amostras={[48]} />)
    expect(screen.getByText('FPS ao vivo · Agora 48 FPS, mínimo 48 FPS, máximo 48 FPS, 1 amostra.')).toBeInTheDocument()
    expect(screen.getByRole('img').querySelector('circle')).not.toBeNull()
  })

  it('várias amostras: linha com um ponto por amostra e resumo em texto', () => {
    render(<GraficoFps amostras={[60, 42, 51]} />)
    const linha = screen.getByRole('img').querySelector('polyline')
    expect(linha?.getAttribute('points')?.split(' ')).toHaveLength(3)
    expect(screen.getByText(/Agora 51 FPS, mínimo 42 FPS, máximo 60 FPS, 3 amostras/)).toBeInTheDocument()
  })

  it('FPS constante não quebra a escala (sem NaN)', () => {
    render(<GraficoFps amostras={[60, 60, 60]} />)
    expect(screen.getByRole('img').querySelector('polyline')?.getAttribute('points')).not.toContain('NaN')
  })
})
