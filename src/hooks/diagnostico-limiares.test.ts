import { describe, it, expect } from 'vitest'
import * as limiaresDiagnostico from './diagnostico-limiares'
import {
  COBERTURA_MINIMA,
  CPU_ALTA_PCT,
  DISCO_CHEIO_PCT,
  HORAS_COMPLETAS_MINIMAS,
  JANELA_24H_SEGUNDOS,
  JANELA_PADRAO_SEGUNDOS,
  MAX_CONSUMIDORES,
  PICO_CPU_DIFERENCA_PCT,
  PICO_CPU_MEDIA_MINIMA_PCT,
  RAM_ALTA_PCT,
  RAM_SUBINDO_GANHO_PCT,
  RAM_SUBINDO_HORAS_MINIMAS,
  REANALISE_MS,
  SWAP_ALTA_PCT,
} from './diagnostico-limiares'
import {
  AVISO_FIXO,
  CRITICO_PADRAO,
  FAIXAS_CRITICO,
  montarLimiares,
  type Criticos,
} from '../components/Detalhe/regras-detalhe'

describe('valores padrão do diagnóstico (RN28)', () => {
  it('guarda cada limiar com o valor documentado', () => {
    expect({
      JANELA_PADRAO_SEGUNDOS,
      CPU_ALTA_PCT,
      RAM_ALTA_PCT,
      SWAP_ALTA_PCT,
      DISCO_CHEIO_PCT,
      COBERTURA_MINIMA,
      REANALISE_MS,
      MAX_CONSUMIDORES,
      JANELA_24H_SEGUNDOS,
      HORAS_COMPLETAS_MINIMAS,
      PICO_CPU_MEDIA_MINIMA_PCT,
      PICO_CPU_DIFERENCA_PCT,
      RAM_SUBINDO_HORAS_MINIMAS,
      RAM_SUBINDO_GANHO_PCT,
    }).toEqual({
      JANELA_PADRAO_SEGUNDOS: 300,
      CPU_ALTA_PCT: 75,
      RAM_ALTA_PCT: 85,
      SWAP_ALTA_PCT: 25,
      DISCO_CHEIO_PCT: 90,
      COBERTURA_MINIMA: 0.9,
      REANALISE_MS: 60_000,
      MAX_CONSUMIDORES: 3,
      JANELA_24H_SEGUNDOS: 86_400,
      HORAS_COMPLETAS_MINIMAS: 6,
      PICO_CPU_MEDIA_MINIMA_PCT: 60,
      PICO_CPU_DIFERENCA_PCT: 20,
      RAM_SUBINDO_HORAS_MINIMAS: 4,
      RAM_SUBINDO_GANHO_PCT: 10,
    })
  })

  it('exporta só as constantes esperadas, todas numéricas (nada some ou entra sem teste)', () => {
    const exportados = Object.entries(limiaresDiagnostico)
    expect(exportados).toHaveLength(14)
    for (const [nome, valor] of exportados) {
      expect(typeof valor, nome).toBe('number')
      expect(Number.isFinite(valor), nome).toBe(true)
    }
  })

  it('tempos fecham em unidades inteiras: 24 h = 86 400 s, 5 min = 300 s, 60 s = 60 000 ms', () => {
    expect(JANELA_24H_SEGUNDOS).toBe(24 * 60 * 60)
    expect(JANELA_PADRAO_SEGUNDOS).toBe(5 * 60)
    expect(REANALISE_MS).toBe(60 * 1000)
    expect(JANELA_PADRAO_SEGUNDOS).toBeLessThan(JANELA_24H_SEGUNDOS)
  })

  it('contagens são inteiros positivos e a cobertura é fração entre 0 e 1 (exclusivo do 0)', () => {
    for (const n of [MAX_CONSUMIDORES, HORAS_COMPLETAS_MINIMAS, RAM_SUBINDO_HORAS_MINIMAS]) {
      expect(Number.isInteger(n)).toBe(true)
      expect(n).toBeGreaterThan(0)
    }
    expect(COBERTURA_MINIMA).toBeGreaterThan(0)
    expect(COBERTURA_MINIMA).toBeLessThanOrEqual(1)
  })

  it('a tendência de RAM precisa caber nas horas completas mínimas e nas 24 h do dia', () => {
    expect(RAM_SUBINDO_HORAS_MINIMAS).toBeLessThanOrEqual(HORAS_COMPLETAS_MINIMAS)
    expect(HORAS_COMPLETAS_MINIMAS).toBeLessThanOrEqual(JANELA_24H_SEGUNDOS / 3600)
  })

  it('percentuais ficam entre 0 e 100 e o pico de CPU cabe na escala (média mínima + diferença)', () => {
    const percentuais = [
      CPU_ALTA_PCT,
      RAM_ALTA_PCT,
      SWAP_ALTA_PCT,
      DISCO_CHEIO_PCT,
      PICO_CPU_MEDIA_MINIMA_PCT,
      PICO_CPU_DIFERENCA_PCT,
      RAM_SUBINDO_GANHO_PCT,
    ]
    for (const p of percentuais) {
      expect(p).toBeGreaterThan(0)
      expect(p).toBeLessThanOrEqual(100)
    }
    // Um pico de 100% ainda pode ser 20 pontos acima da média das outras horas
    expect(PICO_CPU_MEDIA_MINIMA_PCT).toBeLessThanOrEqual(100)
    expect(100 - PICO_CPU_DIFERENCA_PCT).toBeGreaterThan(0)
  })
})

describe('relação com os limiares da RN18 (Configurações)', () => {
  const padrao = montarLimiares(CRITICO_PADRAO)

  it('CPU alta coincide com o limite de Atenção da CPU', () => {
    expect(CPU_ALTA_PCT).toBe(padrao.cpuUso.warn)
    expect(CPU_ALTA_PCT).toBe(AVISO_FIXO.cpuUso)
  })

  it('RAM alta fica acima do Atenção e abaixo do Crítico padrão', () => {
    expect(RAM_ALTA_PCT).toBeGreaterThan(padrao.ramUso.warn)
    expect(RAM_ALTA_PCT).toBeLessThan(padrao.ramUso.crit)
  })

  it('disco quase cheio fica entre o Atenção e o Crítico padrão do disco', () => {
    expect(DISCO_CHEIO_PCT).toBeGreaterThan(padrao.discoUso.warn)
    expect(DISCO_CHEIO_PCT).toBeLessThan(padrao.discoUso.crit)
  })

  it('RAM alta e disco cheio cabem na faixa editável do Crítico (RN18)', () => {
    const [minRam, maxRam] = FAIXAS_CRITICO.ramUso
    const [minDisco, maxDisco] = FAIXAS_CRITICO.discoUso
    expect(RAM_ALTA_PCT).toBeGreaterThanOrEqual(minRam)
    expect(RAM_ALTA_PCT).toBeLessThanOrEqual(maxRam)
    expect(DISCO_CHEIO_PCT).toBeGreaterThanOrEqual(minDisco)
    expect(DISCO_CHEIO_PCT).toBeLessThanOrEqual(maxDisco)
  })

  it('o diagnóstico não guarda limiar de temperatura nem de Crítico: tudo vem da RN18', () => {
    const nomes = Object.keys(limiaresDiagnostico)
    expect(nomes.filter((n) => /TEMP|CRITICO/i.test(n))).toEqual([])
  })

  it('limiares configurados: Atenção continua fixo e o Crítico muda o que o diagnóstico lê', () => {
    const configurados: Criticos = { ...CRITICO_PADRAO, cpuUso: 80, ramUso: 88, cpuTemperatura: 95 }
    const lidos = montarLimiares(configurados)
    expect(lidos.cpuUso).toEqual({ warn: 75, crit: 80 })
    expect(lidos.ramUso).toEqual({ warn: 75, crit: 88 })
    expect(lidos.cpuTemperatura).toEqual({ warn: 70, crit: 95 })
    // Chaves não alteradas seguem o padrão
    expect(lidos.discoUso).toEqual(padrao.discoUso)
    // Os limiares do diagnóstico (premissas fixas) não se movem com a configuração
    expect(CPU_ALTA_PCT).toBe(lidos.cpuUso.warn)
    expect(RAM_ALTA_PCT).toBeLessThan(lidos.ramUso.crit)
  })

  it('no menor Crítico de RAM permitido (50%) a RAM alta já passa dele: a regra do Crítico tem de vencer', () => {
    // Documenta a borda: com Crítico configurado abaixo de RAM_ALTA_PCT, "RAM alta" não é mais o teto
    const [minRam] = FAIXAS_CRITICO.ramUso
    const lidos = montarLimiares({ ...CRITICO_PADRAO, ramUso: minRam })
    expect(RAM_ALTA_PCT).toBeGreaterThan(lidos.ramUso.crit)
  })
})
