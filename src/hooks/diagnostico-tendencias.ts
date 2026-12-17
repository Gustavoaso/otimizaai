import type { Achado } from './diagnostico'
import type { HoraHistorico } from './useHistoricoHoras'
import {
  HORAS_COMPLETAS_MINIMAS,
  PICO_CPU_DIFERENCA_PCT,
  PICO_CPU_MEDIA_MINIMA_PCT,
  RAM_SUBINDO_GANHO_PCT,
  RAM_SUBINDO_HORAS_MINIMAS,
} from './diagnostico-limiares'

// Tendências de 24 h (RN28.9): funções puras sobre as horas já agregadas no banco (RN28.8).

const HORA = 3600

export interface HorasDiagnostico {
  cpuUso: HoraHistorico[]
  ramUso: HoraHistorico[]
}

const agoraSegundos = () => Math.floor(Date.now() / 1000)

/**
 * Só hora cheia inteira dentro da janela de 24 h vale para tendência (RN28.8): fora a hora incompleta,
 * a hora em andamento (hora + 1 h > agora) e a primeira, cortada pelo início da janela (hora < agora - 24 h),
 * que o banco pode marcar como completas só porque contam o trecho decorrido.
 */
export function horasCompletas(horas: HoraHistorico[], agora: number = agoraSegundos()): HoraHistorico[] {
  const desde = agora - 24 * HORA
  return horas
    .filter((h) => !h.incompleta && Number.isFinite(h.media) && h.hora + HORA <= agora && h.hora >= desde)
    .sort((a, b) => a.hora - b.hora)
}

/** Menor quantidade de horas completas entre CPU e RAM: é ela que decide se há dados para analisar */
export function contarHorasCompletas(horas: HorasDiagnostico, agora: number = agoraSegundos()): number {
  return Math.min(horasCompletas(horas.cpuUso, agora).length, horasCompletas(horas.ramUso, agora).length)
}

/** "03:00", no fuso local do sistema (a hora cheia do banco também é local) */
export function rotuloHora(hora: number): string {
  return `${String(new Date(hora * 1000).getHours()).padStart(2, '0')}:00`
}

const pct = (n: number) => `${n.toFixed(0)}%`

export function achadoPicoCpu(horasCpu: HoraHistorico[], agora: number = agoraSegundos()): Achado | null {
  const completas = horasCompletas(horasCpu, agora)
  if (completas.length < HORAS_COMPLETAS_MINIMAS) return null
  const pico = completas.reduce((maior, h) => (h.media > maior.media ? h : maior))
  const outras = completas.filter((h) => h !== pico)
  const mediaOutras = outras.reduce((soma, h) => soma + h.media, 0) / outras.length
  if (pico.media < PICO_CPU_MEDIA_MINIMA_PCT || pico.media - mediaOutras < PICO_CPU_DIFERENCA_PCT) return null
  return {
    id: 'cpu-pico-hora',
    gravidade: 'atencao',
    titulo: `Pico de CPU por volta das ${rotuloHora(pico.hora)}`,
    evidencia: [
      `Hora de maior uso: ${rotuloHora(pico.hora)} (horário local), média de ${pct(pico.media)} (máximo ${pct(pico.maximo)})`,
      `Média das outras ${outras.length} horas completas: ${pct(mediaOutras)}`,
    ],
    causa: 'Uma tarefa agendada, um backup, uma atualização ou um jogo ou uso recorrente nesse horário podem explicar a carga.',
    observacao:
      'O OtimizaAí ainda não mede o uso de CPU por programa, então não consegue dizer qual é o responsável. Use o gerenciador de tarefas do sistema no horário do pico.',
    recomendacao: { tela: 'cpu', rotulo: 'Ver detalhes da CPU' },
  }
}

/** Sequência mais recente de horas completas vizinhas, cada uma com média maior que a anterior */
function sequenciaCrescente(completas: HoraHistorico[]): HoraHistorico[] {
  const sequencia: HoraHistorico[] = []
  for (let i = completas.length - 1; i >= 0; i--) {
    const atual = completas[i]!
    const seguinte = sequencia[0]
    if (seguinte && (seguinte.hora - atual.hora !== HORA || seguinte.media <= atual.media)) break
    sequencia.unshift(atual)
  }
  return sequencia
}

export function achadoRamSubindo(horasRam: HoraHistorico[], limiteCritico: number, agora: number = agoraSegundos()): Achado | null {
  const sequencia = sequenciaCrescente(horasCompletas(horasRam, agora))
  if (sequencia.length < RAM_SUBINDO_HORAS_MINIMAS) return null
  const primeira = sequencia[0]!
  const ultima = sequencia[sequencia.length - 1]!
  const ganho = ultima.media - primeira.media
  if (ganho < RAM_SUBINDO_GANHO_PCT) return null
  return {
    id: 'ram-subindo',
    gravidade: ultima.media >= limiteCritico ? 'critico' : 'atencao',
    titulo: `RAM subindo há ${sequencia.length} horas`,
    evidencia: [
      `Média por hora (${rotuloHora(primeira.hora)} a ${rotuloHora(ultima.hora)}, horário local): ${sequencia.map((h) => pct(h.media)).join(' → ')}`,
      `Ganho no período: ${ganho.toFixed(0)} pontos percentuais em ${sequencia.length} horas seguidas`,
      `Limite Crítico de RAM configurado: ${pct(limiteCritico)}`,
    ],
    causa: 'Um programa pode estar vazando memória, ou acumulando cache, e não devolvendo; sem reiniciá-lo, o uso tende a continuar subindo.',
    consumidores: [],
    recomendacao: { tela: 'liberar-ram', rotulo: 'Abrir Liberar RAM' },
  }
}
