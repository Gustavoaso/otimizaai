import { describe, it, expect } from 'vitest'
import {
  caminhoArea,
  caminhoLinha,
  estatisticasDasHoras,
  estatisticasDe,
  gigabytes,
  gigahertz,
  horaDoPico,
  montarDados,
  nivelDaNota,
  numero,
  paraCoordenadas,
  pontosNaJanela,
  rotulosEixoY,
  textoAtualizado,
  threadsAtivas,
  trechosDe,
  JANELAS,
  JANELA_INICIAL,
} from './regras-visao-geral'

const p = (timestamp: number, valor: number) => ({ timestamp, valor })

describe('textoAtualizado', () => {
  const agora = new Date(2026, 0, 1, 12, 0, 30)
  it('conta segundos e minutos desde a última leitura', () => {
    expect(textoAtualizado(new Date(2026, 0, 1, 12, 0, 29), agora)).toBe('Atualizado há 1 s')
    expect(textoAtualizado(new Date(2026, 0, 1, 12, 0, 30), agora)).toBe('Atualizado há 0 s')
    expect(textoAtualizado(new Date(2026, 0, 1, 11, 58, 30), agora)).toBe('Atualizado há 2 min')
  })
  it('sem leitura não inventa horário; relógio atrasado não dá tempo negativo', () => {
    expect(textoAtualizado(null, agora)).toBe('Sem leitura')
    expect(textoAtualizado(new Date(2026, 0, 1, 12, 5, 0), agora)).toBe('Atualizado há 0 s')
  })
})

describe('janelas', () => {
  it('são 1 min, 5 min, 1 h e 24 h; a inicial é 5 min; só 24 h não tem período anterior', () => {
    expect(JANELAS.map((j) => j.rotulo)).toEqual(['1 min', '5 min', '1 h', '24 h'])
    expect(JANELAS[JANELA_INICIAL]?.rotulo).toBe('5 min')
    expect(JANELAS.map((j) => j.anterior)).toEqual(['1 min antes', '5 min antes', '1 h antes', null])
  })
})

describe('pontosNaJanela e trechosDe', () => {
  const serie = [p(100, 1), p(200, 2), p(300, 3), p(400, 4)]
  it('separa o período atual (fim - janela, fim] e desloca o anterior para cima dele', () => {
    expect(pontosNaJanela(serie, 400, 200)).toEqual([p(300, 3), p(400, 4)])
    expect(pontosNaJanela(serie, 400, 200, 200)).toEqual([p(300, 1), p(400, 2)])
  })
  it('lista vazia e janela sem pontos dão lista vazia', () => {
    expect(pontosNaJanela([], 400, 200)).toEqual([])
    expect(pontosNaJanela(serie, 50, 10)).toEqual([])
  })
  it('buraco de mais de 15 s interrompe a linha; 15 s exatos não', () => {
    expect(trechosDe([p(1, 1), p(16, 1), p(32, 1)])).toEqual([[p(1, 1), p(16, 1)], [p(32, 1)]])
    expect(trechosDe([])).toEqual([])
  })
})

describe('desenho', () => {
  it('converte para o desenho 100 x 50: x pela janela, y pelo topo, com limites', () => {
    expect(paraCoordenadas([p(100, 50), p(200, 100), p(300, 250), p(50, -5)], 200, 100, 100)).toEqual([
      [0, 25],
      [100, 0],
      [100, 0],
      [0, 50],
    ])
  })
  it('gera linha e área; trecho de um ponto só não vira área', () => {
    const t: [number, number][][] = [[[0, 10], [100, 20]], [[50, 5]]]
    expect(caminhoLinha(t)).toBe('M0.00,10.00 L100.00,20.00 M50.00,5.00')
    expect(caminhoArea(t)).toBe('M0.00,10.00 L100.00,20.00 L100.00,50 L0.00,50 Z')
    expect(caminhoLinha([])).toBe('')
  })
  it('percentual tem topo 100; sem teto fixo a escala acompanha o maior valor das duas linhas', () => {
    const atuais = [p(150, 3), p(200, 4)]
    const anteriores = [p(100, 9), p(120, 1)]
    const dados = montarDados(atuais, anteriores, 200, 100, null, 15, (m) => m * 10)
    expect(dados.topo).toBe(90)
    expect(dados.semLinha).toBe(false)
    expect(dados.ponta).toEqual([100, 50 * (1 - 4 / 90)])
    expect(montarDados(atuais, [], 200, 100, 100, 15, () => 1).topo).toBe(100)
  })
  it('menos de 2 pontos não tem linha', () => {
    expect(montarDados([p(200, 1)], [], 200, 100, 100, 15, () => 1).semLinha).toBe(true)
    expect(montarDados([], [], 200, 100, 100, 15, () => 1).ponta).toBeNull()
  })
})

describe('estatísticas', () => {
  it('média, pico, mínimo e quando foi o pico', () => {
    expect(estatisticasDe([p(1, 10), p(2, 50), p(3, 30)])).toEqual({ media: 30, pico: 50, minimo: 10, picoEm: 2 })
  })
  it('sem pontos, ou só com valores inválidos, não há estatística', () => {
    expect(estatisticasDe([])).toBeNull()
    expect(estatisticasDe([p(1, Number.NaN)])).toBeNull()
  })
  it('24 h: média ponderada pelas amostras, maior máximo, menor mínimo (só horas com amostra)', () => {
    const horas = [
      { hora: 0, media: 20, minimo: 8, maximo: 40, amostras: 3600, incompleta: false },
      { hora: 3600, media: 60, minimo: 12, maximo: 90, amostras: 1200, incompleta: true },
      { hora: 7200, media: 99, minimo: 1, maximo: 99, amostras: 0, incompleta: true },
    ]
    expect(estatisticasDasHoras(horas)).toEqual({ media: 30, pico: 90, minimo: 8, picoEm: 3600 })
    expect(estatisticasDasHoras([])).toBeNull()
  })
  it('hora do pico: hh:mm nas janelas curtas e hora cheia em 24 h', () => {
    const t = new Date(2026, 0, 1, 14, 32, 5).getTime() / 1000
    expect(horaDoPico(t, false)).toBe('14:32')
    expect(horaDoPico(t, true)).toBe('14h')
    expect(horaDoPico(new Date(2026, 0, 1, 9, 5, 0).getTime() / 1000, false)).toBe('09:05')
  })
})

describe('textos e notas', () => {
  it('números com vírgula decimal', () => {
    expect(numero(0, 1)).toBe('0,0')
    expect(numero(3.94, 1)).toBe('3,9')
    expect(gigahertz(3900)).toBe('3,9 GHz')
    expect(gigabytes(12800)).toBe('12,5')
  })
  it('eixo y: percentual com "%" só no topo; rede em Mbps', () => {
    expect(rotulosEixoY(100, '%')).toEqual(['100%', '75', '50', '25', '0'])
    expect(rotulosEixoY(500, 'Mbps')).toEqual(['500 Mbps', '375', '250', '125', '0'])
    expect(rotulosEixoY(1, 'Mbps')).toEqual(['1 Mbps', '0,75', '0,50', '0,25', '0'])
  })
  it('nota: 80 ou mais é bom, 50 ou mais atenção, abaixo disso crítico (health.rs)', () => {
    expect([100, 80, 79, 50, 49, 0].map(nivelDaNota)).toEqual(['ok', 'ok', 'warn', 'warn', 'crit', 'crit'])
  })
  it('thread ativa é núcleo com pelo menos 1% de uso; valores inválidos não contam', () => {
    expect(threadsAtivas([0, 0.9, 1, 50, Number.NaN])).toBe(2)
    expect(threadsAtivas([])).toBe(0)
  })
})
