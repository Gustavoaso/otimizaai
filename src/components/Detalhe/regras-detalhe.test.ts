import { describe, it, expect } from 'vitest'
import { alertaTermico, formatarTotal, LIMIARES, nivelDe, separarTrechos, topoDaEscala } from './regras-detalhe'

describe('regras das telas de detalhe', () => {
  it('nivelDe: normal, limites e entradas recusadas', () => {
    expect(nivelDe(74.9, LIMIARES.cpuUso)).toBe('ok')
    expect(nivelDe(75, LIMIARES.cpuUso)).toBe('warn')
    expect(nivelDe(90, LIMIARES.cpuUso)).toBe('crit')
    expect(nivelDe(null, LIMIARES.cpuUso)).toBeNull()
    expect(nivelDe(undefined, LIMIARES.cpuUso)).toBeNull()
    expect(nivelDe(Number.NaN, LIMIARES.cpuUso)).toBeNull()
  })

  it('alertaTermico: só a partir de 85 °C e nunca sem sensor', () => {
    expect(alertaTermico('GPU', 84.9)).toBeNull()
    expect(alertaTermico('GPU', null)).toBeNull()
    expect(alertaTermico('GPU', 90)).toBe('GPU em 90°C — acima do limite configurado de 85°C')
  })

  it('separarTrechos: interrompe a linha só em buraco maior que 15 s', () => {
    const pontos = [0, 15, 31, 32].map((timestamp) => ({ timestamp, valor: 1 }))
    expect(separarTrechos(pontos).map((t) => t.map((p) => p.timestamp))).toEqual([[0, 15], [31, 32]])
    expect(separarTrechos([])).toEqual([])
  })

  it('topoDaEscala: arredonda para 1, 2 ou 5 e nunca zera', () => {
    expect(topoDaEscala(0)).toBe(1)
    expect(topoDaEscala(Number.NaN)).toBe(1)
    expect(topoDaEscala(1.2)).toBe(2)
    expect(topoDaEscala(40)).toBe(50)
    expect(topoDaEscala(100)).toBe(100)
    expect(topoDaEscala(101)).toBe(200)
  })

  it('formatarTotal: troca para GB a partir de 1024 MB', () => {
    expect(formatarTotal(1023)).toBe('1023 MB')
    expect(formatarTotal(1024)).toBe('1.0 GB')
  })
})
