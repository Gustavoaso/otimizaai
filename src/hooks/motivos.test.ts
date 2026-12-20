import { describe, expect, it } from 'vitest'
import { textoSemTemperatura, textoSemUsoGpu } from './motivos'

describe('textos de leitura ausente', () => {
  it('explica o sensor que o Windows não expõe', () => {
    expect(textoSemTemperatura('CPU', 'sem_sensor_no_windows')).toBe(
      'Indisponível: o Windows não expõe a temperatura da CPU sem um driver de sensor.',
    )
  })

  it('motivo ausente ou desconhecido cai no texto genérico', () => {
    for (const motivo of [null, undefined, 'outro']) {
      expect(textoSemTemperatura('GPU', motivo)).toBe('Indisponível: o sistema não informa a temperatura da GPU.')
      expect(textoSemUsoGpu(motivo)).toMatch(/não conseguiu ler o uso da GPU/)
    }
  })

  it('cada motivo do Rust tem texto próprio', () => {
    const textos = new Set([
      ...['sem_sensor_no_windows', 'sem_sensor', 'leitura_invalida'].map(m => textoSemTemperatura('CPU', m)),
      ...['contador_indisponivel', 'sem_dados', 'sem_leitura_neste_sistema'].map(textoSemUsoGpu),
    ])
    expect(textos.size).toBe(6)
  })
})
