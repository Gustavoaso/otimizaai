import { cleanup, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { GraficoHoras } from './GraficoHoras'

const HORA = 3600
const AGORA = 1_800_000_000 - (1_800_000_000 % HORA) + 1800 // meio da hora
const inicio = AGORA - 1800
const h = (hora: number, incompleta = false) => ({ hora, media: 50, minimo: 40, maximo: 60, amostras: 3600, incompleta })

afterEach(cleanup)

describe('GraficoHoras', () => {
  it('a hora em andamento tem classe própria e texto acessível; a completa não', () => {
    render(<GraficoHoras titulo="CPU" horas={[h(inicio - 2 * HORA), h(inicio - HORA), h(inicio)]} agora={AGORA} />)
    const barras = Array.from(document.querySelectorAll('rect'))
    expect(barras).toHaveLength(3)
    expect(barras[2]?.getAttribute('class')).toMatch(/barraParcial/)
    expect(barras[2]?.querySelector('title')?.textContent).toContain('hora em andamento ou parcial')
    expect(barras[1]?.getAttribute('class')).not.toMatch(/barraParcial/)
    expect(barras[1]?.querySelector('title')?.textContent).not.toContain('andamento')
  })

  it('a primeira hora, cortada pelo início da janela, também é parcial', () => {
    render(<GraficoHoras titulo="CPU" horas={[h(AGORA - 24 * HORA - 1800), h(inicio - HORA)]} agora={AGORA} />)
    const barras = Array.from(document.querySelectorAll('rect'))
    expect(barras[0]?.getAttribute('class')).toMatch(/barraParcial/)
    expect(barras[1]?.getAttribute('class')).not.toMatch(/barraParcial/)
  })

  it('hora incompleta fora de andamento mantém o próprio texto, sem marca de andamento', () => {
    render(<GraficoHoras titulo="CPU" horas={[h(inicio - HORA, true), h(inicio)]} agora={AGORA} />)
    const titulo = document.querySelectorAll('rect')[0]?.querySelector('title')?.textContent
    expect(titulo).toContain('hora incompleta')
    expect(titulo).not.toContain('andamento')
  })

  it('a legenda explica a hora em andamento com texto', () => {
    render(<GraficoHoras titulo="CPU" horas={[h(inicio)]} agora={AGORA} />)
    expect(screen.getByText(/Hora em andamento ou parcial \(não entra nas tendências\)/)).toBeTruthy()
  })
})
