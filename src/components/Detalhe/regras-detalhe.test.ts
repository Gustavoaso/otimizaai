import { describe, it, expect } from 'vitest'
import {
  alertaTermico,
  CRITICO_PADRAO,
  formatarTotal,
  LIMIARES,
  montarLimiares,
  nivelDe,
  separarTrechos,
  topoDaEscala,
  validarCritico,
} from './regras-detalhe'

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
    expect(alertaTermico('GPU', 84.9, LIMIARES.gpuTemperatura)).toBeNull()
    expect(alertaTermico('GPU', null, LIMIARES.gpuTemperatura)).toBeNull()
    expect(alertaTermico('GPU', 90, LIMIARES.gpuTemperatura)).toBe('GPU em 90°C — acima do limite configurado de 85°C')
  })

  it('alertaTermico: usa o limite editado no texto e na decisão', () => {
    const editado = montarLimiares({ ...CRITICO_PADRAO, cpuTemperatura: 75 }).cpuTemperatura
    expect(alertaTermico('CPU', 80, editado)).toBe('CPU em 80°C — acima do limite configurado de 75°C')
    expect(alertaTermico('CPU', 80, LIMIARES.cpuTemperatura)).toBeNull()
  })

  it('validarCritico: aceita a faixa válida e recusa o resto com o motivo (RN14)', () => {
    // Uso: de 50 a 100, mas acima do Warn (75 na CPU)
    expect(validarCritico('cpuUso', 76)).toBeNull()
    expect(validarCritico('cpuUso', 100)).toBeNull()
    expect(validarCritico('cpuUso', 101)).toContain('deve ficar entre 50% e 100%')
    expect(validarCritico('cpuUso', 75)).toContain('maior que o de atenção (75%)')
    expect(validarCritico('cpuUso', 49)).toContain('deve ficar entre 50% e 100%')
    // Temperatura: de 60 a 100 °C, acima de 70 °C
    expect(validarCritico('gpuTemperatura', 71)).toBeNull()
    expect(validarCritico('gpuTemperatura', 70)).toContain('maior que o de atenção (70°C)')
    expect(validarCritico('gpuTemperatura', 59)).toContain('entre 60°C e 100°C')
    expect(validarCritico('discoUso', 80)).toContain('maior que o de atenção (80%)')
    for (const ruim of [Number.NaN, 90.5, '90', null, undefined]) {
      expect(validarCritico('ramUso', ruim)).toContain('informe um número inteiro')
    }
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
