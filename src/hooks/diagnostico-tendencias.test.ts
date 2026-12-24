import { describe, it, expect } from 'vitest'
import {
  achadoPicoCpu as picoCpu,
  achadoRamSubindo as ramSubindo,
  contarHorasCompletas,
  horasCompletas,
  rotuloHora,
} from './diagnostico-tendencias'
import type { HoraHistorico } from './useHistoricoHoras'

// Hora cheia local: 2026-01-01 00:00 + n horas (independe do fuso da máquina)
const INICIO = new Date(2026, 0, 1, 0, 0, 0).getTime() / 1000
const h = (n: number, media: number, incompleta = false): HoraHistorico => ({
  hora: INICIO + n * 3600,
  media,
  minimo: Math.max(0, media - 10),
  maximo: Math.min(100, media + 10),
  amostras: incompleta ? 100 : 3600,
  incompleta,
})
// "Agora" fixo: todas as horas dos testes (0 a 11) são cheias e estão dentro da janela
const AGORA = INICIO + 12 * 3600
const achadoPicoCpu = (horas: HoraHistorico[]) => picoCpu(horas, AGORA)
const achadoRamSubindo = (horas: HoraHistorico[], limite: number) => ramSubindo(horas, limite, AGORA)
const horasDe = (medias: number[], deslocamento = 0) => medias.map((m, i) => h(i + deslocamento, m))

describe('horasCompletas', () => {
  it('descarta hora incompleta e ordena por hora', () => {
    const r = horasCompletas([h(2, 10), h(0, 10, true), h(1, 10)], AGORA)
    expect(r.map((x) => x.hora)).toEqual([INICIO + 3600, INICIO + 7200])
  })
  it('conta o menor número de horas completas entre CPU e RAM', () => {
    expect(contarHorasCompletas({ cpuUso: horasDe([1, 1, 1, 1]), ramUso: [...horasDe([1, 1, 1]), h(9, 1, true)] }, AGORA)).toBe(3)
  })
})

describe('rotuloHora', () => {
  it('mostra a hora local com dois dígitos', () => {
    expect(rotuloHora(INICIO + 3 * 3600)).toBe('03:00')
    expect(rotuloHora(INICIO + 15 * 3600)).toBe('15:00')
  })
})

describe('achadoPicoCpu', () => {
  const base = [20, 20, 20, 20, 20]
  it('pico de 60% com 40 pontos acima das outras: Atenção, com hora e médias na evidência', () => {
    const a = achadoPicoCpu(horasDe([...base.slice(0, 3), 80, ...base.slice(3)]))!
    expect(a.id).toBe('cpu-pico-hora')
    expect(a.gravidade).toBe('atencao')
    expect(a.titulo).toContain('03:00')
    expect(a.evidencia.join(' ')).toMatch(/03:00.*80%/)
    expect(a.evidencia.join(' ')).toMatch(/outras 5 horas completas: 20%/)
    expect(a.recomendacao?.tela).toBe('cpu')
  })
  it('limite: média de exatamente 60% e exatamente 20 pontos acima já é achado', () => {
    // outras = 40% -> diferença 20
    expect(achadoPicoCpu(horasDe([40, 40, 40, 40, 40, 60]))).not.toBeNull()
  })
  it('média do pico abaixo de 60% não é achado, mesmo com diferença grande', () => {
    expect(achadoPicoCpu(horasDe([5, 5, 5, 5, 5, 59.9]))).toBeNull()
  })
  it('diferença abaixo de 20 pontos não é achado, mesmo com média alta', () => {
    expect(achadoPicoCpu(horasDe([41, 41, 41, 41, 41, 60]))).toBeNull()
  })
  it('com menos de 6 horas completas não palpita', () => {
    expect(achadoPicoCpu(horasDe([10, 10, 10, 10, 95]))).toBeNull()
  })
  it('hora incompleta não conta nem como pico nem para completar as 6 horas', () => {
    const horas = [...horasDe([10, 10, 10, 10, 10]), h(5, 99, true)]
    expect(achadoPicoCpu(horas)).toBeNull()
    expect(achadoPicoCpu([...horasDe([10, 10, 10, 10, 10, 10]), h(6, 99, true)])).toBeNull()
  })
  it('sem horas ou com dado inválido devolve null', () => {
    expect(achadoPicoCpu([])).toBeNull()
    expect(achadoPicoCpu(horasDe([10, 10, 10, 10, 10, Number.NaN]))).toBeNull()
  })
})

describe('achadoRamSubindo', () => {
  const CRIT = 90
  it('4 horas seguidas subindo com ganho de 10 pontos: Atenção, com a sequência na evidência', () => {
    const a = achadoRamSubindo(horasDe([50, 54, 58, 60]), CRIT)!
    expect(a.id).toBe('ram-subindo')
    expect(a.gravidade).toBe('atencao')
    expect(a.evidencia[0]).toContain('50% → 54% → 58% → 60%')
    expect(a.evidencia[1]).toContain('10 pontos percentuais em 4 horas')
    expect(a.recomendacao?.tela).toBe('liberar-ram')
  })
  it('só 3 horas subindo não é achado (precisa de mais de 3 h)', () => {
    expect(achadoRamSubindo(horasDe([30, 50, 70]), CRIT)).toBeNull()
  })
  it('ganho de 9,9 pontos não é achado', () => {
    expect(achadoRamSubindo(horasDe([50, 53, 56, 59.9]), CRIT)).toBeNull()
  })
  it('média igual à anterior quebra a sequência', () => {
    expect(achadoRamSubindo(horasDe([50, 60, 60, 70]), CRIT)).toBeNull()
  })
  it('usa a sequência mais recente: queda no meio descarta o trecho antigo', () => {
    expect(achadoRamSubindo(horasDe([10, 20, 30, 40, 35, 40]), CRIT)).toBeNull()
    expect(achadoRamSubindo(horasDe([80, 20, 30, 40, 50]), CRIT)?.titulo).toContain('4 horas')
  })
  it('hora incompleta no meio quebra a sequência (não são horas vizinhas)', () => {
    const horas = [h(0, 50), h(1, 55), h(2, 60, true), h(3, 65), h(4, 70)]
    expect(achadoRamSubindo(horas, CRIT)).toBeNull()
  })
  it('hora ausente (sem amostra) também quebra a sequência', () => {
    expect(achadoRamSubindo([h(0, 50), h(1, 55), h(3, 60), h(4, 70)], CRIT)).toBeNull()
  })
  it('Crítico quando a última média chega ao limite Crítico; Atenção logo abaixo', () => {
    expect(achadoRamSubindo(horasDe([70, 75, 82, 90]), CRIT)?.gravidade).toBe('critico')
    expect(achadoRamSubindo(horasDe([70, 75, 82, 89.9]), CRIT)?.gravidade).toBe('atencao')
  })
  it('sem horas devolve null', () => {
    expect(achadoRamSubindo([], CRIT)).toBeNull()
  })
})

describe('hora em andamento e primeira hora parcial (RN28.8)', () => {
  // 12:01: a hora das 12:00 tem poucas amostras, mas o banco a marca completa (esperadas conta só o trecho decorrido)
  const agora = INICIO + 12 * 3600 + 60
  const atual = h(12, 90) // incompleta: false, amostras: 3600 de mentira; o que vale é a hora
  it('hora atual não entra na sequência de RAM', () => {
    const horas = [h(9, 40), h(10, 45), h(11, 50), h(12, 60)]
    expect(ramSubindo(horas, 90, agora)).toBeNull() // sem a atual restam 3 horas, abaixo do mínimo de 4
    expect(ramSubindo(horas, 90, agora + 3600)?.titulo).toContain('4 horas') // uma hora depois ela já vale
  })
  it('hora atual não vira pico de CPU', () => {
    const horas = [...horasDe([10, 10, 10, 10, 10, 10]), atual]
    expect(picoCpu(horas, agora)).toBeNull()
  })
  it('hora atual e primeira hora parcial não contam no mínimo de horas', () => {
    const primeiraParcial = h(-12, 50) // começa antes de agora - 24 h
    const serie = [...horasDe([1, 1, 1, 1, 1]), atual]
    expect(contarHorasCompletas({ cpuUso: serie, ramUso: serie }, agora)).toBe(5)
    expect(primeiraParcial.hora).toBeLessThan(agora - 24 * 3600)
    expect(horasCompletas([primeiraParcial, h(-11, 1)], agora).map((x) => x.hora)).toEqual([h(-11, 1).hora])
  })
})
