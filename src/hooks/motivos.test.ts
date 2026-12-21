import { describe, expect, it } from 'vitest'
import { textoSemTemperatura, textoSemUsoCpu, textoSemUsoGpu } from './motivos'

describe('textos de leitura ausente', () => {
  it('explica o sensor que o Windows não expõe', () => {
    expect(textoSemTemperatura('CPU', 'sem_sensor_no_windows')).toBe(
      'Indisponível: o Windows não expõe a temperatura da CPU sem um driver de sensor.',
    )
  })

  it('GPU sem NVIDIA tem o texto combinado, sem repetir "Indisponível"', () => {
    expect(textoSemTemperatura('GPU', 'sem_nvidia')).toBe(
      'Leitura de temperatura só em placas NVIDIA e AMD; esta placa/driver não expõe.',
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
      ...['sem_sensor_no_windows', 'sem_sensor', 'leitura_invalida', 'sem_nvidia', 'aguardando_leitura', 'leitura_velha'].map(m => textoSemTemperatura('GPU', m)),
      ...['contador_indisponivel', 'sem_dados', 'sem_leitura_neste_sistema', 'aguardando_leitura', 'leitura_velha'].map(textoSemUsoGpu),
    ])
    expect(textos.size).toBe(11)
  })

  it('CPU: cada motivo tem texto e o desconhecido cai no genérico', () => {
    const textos = new Set(['contador_cpu_indisponivel', 'aguardando_leitura', null].map(textoSemUsoCpu))
    expect(textos.size).toBe(3)
    expect(textoSemUsoCpu('outro')).toMatch(/não conseguiu ler o uso da CPU/)
  })
})
