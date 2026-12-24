import { describe, it, expect } from 'vitest'
import { LIMIARES } from '../components/Detalhe/regras-detalhe'
import { analisar, contarPorGravidade, segundosCobertos, textoDuracao, textoJanela, type EntradaDiagnostico, type SeriesDiagnostico } from './diagnostico'
import type { PontoHistorico } from './useHistorico'
import type { HoraHistorico } from './useHistoricoHoras'

const JANELA = 300

// Um ponto por segundo, todos com o mesmo valor
const serie = (valor: number, segundos = JANELA, inicio = 0): PontoHistorico[] =>
  Array.from({ length: segundos }, (_, i) => ({ timestamp: inicio + i, valor }))

const series = (parcial: Partial<SeriesDiagnostico> = {}): SeriesDiagnostico => ({
  cpuUso: serie(30),
  cpuTemp: serie(55),
  gpuUso: [],
  gpuTemp: [],
  ramUso: serie(50),
  ...parcial,
})

const entrada = (parcial: Partial<EntradaDiagnostico> = {}): EntradaDiagnostico => ({
  janelaSegundos: JANELA,
  series: series(),
  swap: { uso_pct: 0, total_mb: 2048, usada_mb: 0 },
  disco: { nome: 'disco-exemplo', uso_pct: 60, usado_gb: 300, total_gb: 500 },
  coletaParada: false,
  limiares: LIMIARES,
  consumidoresRam: [],
  ...parcial,
})

const ids = (e: EntradaDiagnostico) => analisar(e).achados.map((a) => a.id)

describe('segundosCobertos', () => {
  it('soma o tempo entre amostras e ignora buraco de mais de 15 s', () => {
    const pontos = [...serie(1, 10, 0), ...serie(1, 10, 100)]
    expect(segundosCobertos(pontos)).toBe(18)
  })
  it('sem pontos ou com um só ponto não cobre nada', () => {
    expect(segundosCobertos([])).toBe(0)
    expect(segundosCobertos(serie(1, 1))).toBe(0)
  })
})

describe('analisar: nenhum achado', () => {
  it('com tudo abaixo dos limiares não há achado e resume os maiores valores', () => {
    const r = analisar(entrada())
    expect(r.achados).toEqual([])
    expect(r.insuficiente).toBeNull()
    expect(r.maiores).toEqual(['CPU 30%', 'RAM 50%', 'disco 60%', 'CPU a 55 °C'])
  })
})

describe('analisar: RAM pressionada', () => {
  it('no limite exato (85%) não acusa; acima acusa Atenção', () => {
    expect(ids(entrada({ series: series({ ramUso: serie(85) }) }))).not.toContain('ram')
    const r = analisar(entrada({ series: series({ ramUso: serie(86) }) }))
    expect(r.achados[0]).toMatchObject({ id: 'ram', gravidade: 'atencao' })
  })
  it('vira Crítico no limite Crítico configurado (RN18)', () => {
    const r = analisar(entrada({ series: series({ ramUso: serie(90) }) }))
    expect(r.achados[0]?.gravidade).toBe('critico')
    const mais = { ...LIMIARES, ramUso: { warn: 75, crit: 95 } }
    expect(analisar(entrada({ series: series({ ramUso: serie(90) }), limiares: mais })).achados[0]?.gravidade).toBe('atencao')
  })
  it('swap acima de 25% sozinha acusa Atenção; junto com RAM alta é Crítico', () => {
    const swapAlta = { uso_pct: 26, total_mb: 2048, usada_mb: 532 }
    expect(analisar(entrada({ swap: swapAlta })).achados[0]).toMatchObject({ id: 'ram', gravidade: 'atencao' })
    expect(analisar(entrada({ swap: swapAlta, series: series({ ramUso: serie(86) }) })).achados[0]?.gravidade).toBe('critico')
    expect(ids(entrada({ swap: { uso_pct: 25, total_mb: 2048, usada_mb: 512 } }))).not.toContain('ram')
  })
  it('sem swap configurada (total 0) a swap não conta', () => {
    expect(ids(entrada({ swap: { uso_pct: 100, total_mb: 0, usada_mb: 0 } }))).toEqual([])
  })
  it('leva só os 3 maiores consumidores recebidos', () => {
    const consumidoresRam = ['a', 'b', 'c', 'd'].map((nome, i) => ({ nome, bytes: (4 - i) * 1_000_000_000 }))
    const r = analisar(entrada({ series: series({ ramUso: serie(88) }), consumidoresRam }))
    expect(r.achados[0]?.consumidores?.map((c) => c.nome)).toEqual(['a', 'b', 'c'])
  })
  it('só o achado de RAM leva consumidores', () => {
    const r = analisar(entrada({ series: series({ cpuUso: serie(80) }) }))
    expect(r.achados[0]?.consumidores).toBeUndefined()
  })
})

describe('analisar: gatilho com Crítico configurado (D-072)', () => {
  const criticos = (parcial: Partial<Record<'cpuUso' | 'ramUso' | 'discoUso', number>>) => ({
    ...LIMIARES,
    ...Object.fromEntries(Object.entries(parcial).map(([k, v]) => [k, { warn: 75, crit: v }])),
  }) as EntradaDiagnostico['limiares']

  it('Crítico de CPU em 70% gera achado Crítico em 72%; com o padrão não gera', () => {
    const s = series({ cpuUso: serie(72) })
    expect(ids(entrada({ series: s }))).not.toContain('cpu')
    expect(analisar(entrada({ series: s, limiares: criticos({ cpuUso: 70 }) })).achados[0]).toMatchObject({ id: 'cpu', gravidade: 'critico' })
  })
  it('a carga alta da causa de temperatura usa o gatilho de CPU: 72% com Crítico em 70% conta, com o padrão não', () => {
    const s = series({ cpuTemp: serie(80), cpuUso: serie(72) })
    const causa = (limiares?: EntradaDiagnostico['limiares']) =>
      analisar(entrada({ series: s, ...(limiares && { limiares }) })).achados.find((a) => a.id === 'temp-cpu')?.causa
    expect(causa(criticos({ cpuUso: 70 }))).toMatch(/carga alta e contínua/)
    expect(causa()).toMatch(/sem carga alta/)
  })
  it('vale para RAM e disco, mas só acima do limite', () => {
    expect(analisar(entrada({ series: series({ ramUso: serie(71) }), limiares: criticos({ ramUso: 70 }) })).achados[0]).toMatchObject({ id: 'ram', gravidade: 'critico' })
    expect(ids(entrada({ series: series({ ramUso: serie(70) }), limiares: criticos({ ramUso: 70 }) }))).not.toContain('ram')
    const disco = { nome: 'disco-exemplo', uso_pct: 82, usado_gb: 410, total_gb: 500 }
    expect(analisar(entrada({ disco, limiares: criticos({ discoUso: 80 }) })).achados[0]).toMatchObject({ id: 'disco', gravidade: 'critico' })
    expect(ids(entrada({ disco }))).not.toContain('disco')
  })
  it('Crítico configurado acima do fixo não sobe o gatilho', () => {
    expect(ids(entrada({ series: series({ cpuUso: serie(76) }), limiares: criticos({ cpuUso: 95 }) }))).toContain('cpu')
  })
})

describe('analisar: CPU alta', () => {
  it('75% não acusa; 76% acusa Atenção; limite Crítico acusa Crítico', () => {
    expect(ids(entrada({ series: series({ cpuUso: serie(75) }) }))).not.toContain('cpu')
    expect(analisar(entrada({ series: series({ cpuUso: serie(76) }) })).achados[0]).toMatchObject({ id: 'cpu', gravidade: 'atencao' })
    expect(analisar(entrada({ series: series({ cpuUso: serie(92) }) })).achados[0]?.gravidade).toBe('critico')
  })
  it('usa a média: um pico curto não conta', () => {
    const pontos = serie(40).map((p, i) => (i < 5 ? { ...p, valor: 100 } : p))
    expect(ids(entrada({ series: series({ cpuUso: pontos }) }))).not.toContain('cpu')
  })
  it('diz que não aponta processo', () => {
    const a = analisar(entrada({ series: series({ cpuUso: serie(80) }) })).achados[0]
    expect(a?.observacao).toMatch(/não mede o uso de CPU por programa/)
  })
})

describe('analisar: temperatura alta', () => {
  it('abaixo do limite de Atenção não acusa; no limite acusa Atenção; no Crítico, Crítico', () => {
    expect(ids(entrada({ series: series({ cpuTemp: serie(69) }) }))).not.toContain('temp-cpu')
    expect(analisar(entrada({ series: series({ cpuTemp: serie(70) }) })).achados[0]).toMatchObject({ id: 'temp-cpu', gravidade: 'atencao' })
    expect(analisar(entrada({ series: series({ cpuTemp: serie(85) }) })).achados[0]?.gravidade).toBe('critico')
  })
  it('a causa muda com carga alta ou sem carga', () => {
    const comCarga = analisar(entrada({ series: series({ cpuTemp: serie(80), cpuUso: serie(90) }) })).achados.find((a) => a.id === 'temp-cpu')
    const semCarga = analisar(entrada({ series: series({ cpuTemp: serie(80), cpuUso: serie(20) }) })).achados.find((a) => a.id === 'temp-cpu')
    expect(comCarga?.causa).toMatch(/carga alta e contínua/)
    expect(semCarga?.causa).toMatch(/sem carga alta/)
  })
  it('acusa a GPU separadamente e diz quando não há leitura de uso', () => {
    const r = analisar(entrada({ series: series({ gpuTemp: serie(80) }) }))
    const gpu = r.achados.find((a) => a.id === 'temp-gpu')
    expect(gpu?.titulo).toBe('GPU quente')
    expect(gpu?.evidencia.join(' ')).toMatch(/sem leitura/)
  })
  it('com os dois sensores ausentes avisa em Info e não inventa temperatura', () => {
    const r = analisar(entrada({ series: series({ cpuTemp: [] }) }))
    expect(r.achados).toHaveLength(1)
    expect(r.achados[0]).toMatchObject({ id: 'sem-sensor-temperatura', gravidade: 'info' })
  })
})

describe('analisar: disco', () => {
  it('90% não acusa; 91% acusa Atenção; limite Crítico acusa Crítico', () => {
    const disco = (uso_pct: number) => ({ nome: 'disco-exemplo', uso_pct, usado_gb: uso_pct * 5, total_gb: 500 })
    expect(ids(entrada({ disco: disco(90) }))).toEqual([])
    expect(analisar(entrada({ disco: disco(91) })).achados[0]).toMatchObject({ id: 'disco', gravidade: 'atencao' })
    expect(analisar(entrada({ disco: disco(95) })).achados[0]?.gravidade).toBe('critico')
  })
  it('sem leitura de disco não acusa', () => {
    expect(ids(entrada({ disco: null }))).toEqual([])
  })
})

describe('analisar: dados insuficientes', () => {
  it('janela com poucos dados não palpita sobre RAM e CPU e diz quanto falta', () => {
    const curtas = series({ ramUso: serie(95, 60), cpuUso: serie(95, 60) })
    const r = analisar(entrada({ series: curtas }))
    expect(r.achados).toEqual([])
    expect(r.insuficiente).toEqual({ cobertoSegundos: 59, necessarioSegundos: 270 })
  })
  it('a leitura do disco vale mesmo sem janela completa', () => {
    const r = analisar(entrada({ series: series({ ramUso: [], cpuUso: [] }), disco: { nome: 'disco-exemplo', uso_pct: 97, usado_gb: 485, total_gb: 500 } }))
    expect(r.achados.map((a) => a.id)).toEqual(['disco'])
    expect(r.insuficiente).not.toBeNull()
  })
  it('buraco no histórico não conta como cobertura', () => {
    const comBuraco = [...serie(90, 100, 0), ...serie(90, 100, 1000)]
    const r = analisar(entrada({ series: series({ cpuUso: comBuraco, ramUso: comBuraco }) }))
    expect(r.insuficiente?.cobertoSegundos).toBe(198)
  })
})

describe('analisar: coleta parada', () => {
  it('vira um achado Crítico e pausa todos os outros', () => {
    const r = analisar(entrada({ coletaParada: true, series: series({ cpuUso: serie(99) }), disco: { nome: 'x', uso_pct: 99, usado_gb: 1, total_gb: 1 } }))
    expect(r.coletaParada).toBe(true)
    expect(r.achados.map((a) => a.id)).toEqual(['coleta-parada'])
    expect(r.achados[0]?.gravidade).toBe('critico')
    expect(r.insuficiente).toBeNull()
  })
})

describe('ordem e contagem', () => {
  it('ordena do mais grave ao menos grave e conta por gravidade', () => {
    const r = analisar(
      entrada({
        series: series({ cpuUso: serie(80), cpuTemp: [], ramUso: serie(92) }),
        disco: { nome: 'disco-exemplo', uso_pct: 92, usado_gb: 460, total_gb: 500 },
      }),
    )
    expect(r.achados.map((a) => a.gravidade)).toEqual(['critico', 'atencao', 'atencao', 'info'])
    expect(contarPorGravidade(r.achados)).toEqual({ critico: 1, atencao: 2, info: 1 })
  })
})

describe('textoJanela', () => {
  it('escreve minutos e horas', () => {
    expect(textoJanela(300)).toBe('5 min')
    expect(textoJanela(3600)).toBe('60 min')
    expect(textoJanela(86_400)).toBe('24 h')
  })
})

describe('analisar · janela de 24 h (RN28.9)', () => {
  const INICIO = new Date(2026, 0, 1, 0, 0, 0).getTime() / 1000
  const hora = (n: number, media: number, incompleta = false): HoraHistorico => ({
    hora: INICIO + n * 3600,
    media,
    minimo: media - 5,
    maximo: media + 5,
    amostras: 3600,
    incompleta,
  })
  const horas = (cpu: number[], ram: number[]) => ({ cpuUso: cpu.map((m, i) => hora(i, m)), ramUso: ram.map((m, i) => hora(i, m)) })
  const em24h = (h: ReturnType<typeof horas>, parcial: Partial<EntradaDiagnostico> = {}) =>
    entrada({ janelaSegundos: 86_400, series: series({ cpuUso: [], cpuTemp: [], ramUso: [] }), horas: h, agora: INICIO + 12 * 3600, ...parcial })

  it('menos de 6 horas completas: diz quantas há e quantas faltam, sem achados de tendência', () => {
    const r = analisar(em24h(horas([10, 10, 10, 10, 95], [50, 55, 60, 70, 80])))
    expect(r.insuficiente?.horas).toEqual({ completas: 5, necessarias: 6 })
    expect(r.achados).toEqual([])
  })
  it('o disco quase cheio continua valendo com dados insuficientes', () => {
    const r = analisar(em24h(horas([], []), { disco: { nome: 'disco-exemplo', uso_pct: 95, usado_gb: 475, total_gb: 500 } }))
    expect(r.achados.map((a) => a.id)).toEqual(['disco'])
    expect(r.insuficiente).not.toBeNull()
  })
  it('hora incompleta não conta para as 6 horas', () => {
    const h = horas([10, 10, 10, 10, 10, 10], [10, 10, 10, 10, 10, 10])
    h.cpuUso[5] = hora(5, 10, true)
    expect(analisar(em24h(h)).insuficiente?.horas?.completas).toBe(5)
  })
  it('dados bons e sem tendência: sem achados e com os maiores valores por hora', () => {
    const r = analisar(em24h(horas([30, 32, 31, 30, 29, 31], [50, 49, 50, 51, 50, 49])))
    expect(r.insuficiente).toBeNull()
    expect(r.achados).toEqual([])
    expect(r.maiores).toEqual(['CPU 37%', 'RAM 56%', 'disco 60%'])
  })
  it('pico de CPU e RAM subindo viram achados, o Crítico primeiro, e a RAM leva os consumidores', () => {
    const consumidoresRam = [{ nome: 'Navegador exemplo', bytes: 3_200_000_000 }]
    const r = analisar(em24h(horas([20, 20, 20, 85, 20, 20], [60, 65, 72, 80, 90, 95]), { consumidoresRam }))
    expect(r.achados.map((a) => [a.id, a.gravidade])).toEqual([
      ['ram-subindo', 'critico'],
      ['cpu-pico-hora', 'atencao'],
    ])
    expect(r.achados[0]?.consumidores).toEqual(consumidoresRam)
  })
  it('coleta parada pausa as tendências', () => {
    const r = analisar(em24h(horas([20, 20, 20, 85, 20, 20], [60, 65, 72, 80, 90, 95]), { coletaParada: true }))
    expect(r.achados.map((a) => a.id)).toEqual(['coleta-parada'])
  })
  it('sem as horas (null) trata como sem dados', () => {
    expect(analisar(em24h(horas([], []), { horas: null })).insuficiente?.horas?.completas).toBe(0)
  })
  it('as janelas de 5 min e 60 min continuam sem olhar as horas', () => {
    expect(ids(entrada({ horas: horas([20, 20, 20, 85, 20, 20], [60, 65, 72, 80, 90, 95]) }))).toEqual([])
  })
})

describe('textoDuracao', () => {
  it('abaixo de 60 s mostra segundos', () => {
    expect(textoDuracao(45)).toBe('45 s')
    expect(textoDuracao(0)).toBe('0 s')
  })
  it('a partir de 60 s arredonda para o minuto mais próximo, não para baixo', () => {
    expect(textoDuracao(60)).toBe('1 min')
    expect(textoDuracao(89)).toBe('1 min')
    expect(textoDuracao(90)).toBe('2 min')
    expect(textoDuracao(359)).toBe('6 min')
  })
})
