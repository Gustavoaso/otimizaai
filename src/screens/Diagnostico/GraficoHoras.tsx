import { rotuloHora } from '../../hooks/diagnostico-tendencias'
import type { HoraHistorico } from '../../hooks/useHistoricoHoras'
import styles from './Diagnostico.module.css'

// Média por hora das últimas 24 h (RN28.9). SVG próprio, como o AreaSvg: sem biblioteca de gráficos.
// Hora incompleta: barra tracejada e sem preenchimento, sempre explicada na legenda (nunca só cor).

const LARGURA = 240
const ALTURA = 84
const TOPO = 4
const BASE = ALTURA - 4
const SLOTS = 25 // a hora de 24 h atrás e a atual vêm parciais (RN28.8)
const PASSO = LARGURA / SLOTS

interface Props {
  titulo: string
  /** Horas do banco; null = não foi possível ler */
  horas: HoraHistorico[] | null
}

export function GraficoHoras({ titulo, horas }: Props) {
  if (horas === null) {
    return (
      <section className={styles.cartaoGrafico} aria-label={`${titulo}, últimas 24 h`}>
        <h3 className={styles.rotulo}>{titulo} · 24 h</h3>
        <p className={styles.muted}>Não foi possível ler o histórico por hora agora.</p>
      </section>
    )
  }
  const ordenadas = [...horas].sort((a, b) => a.hora - b.hora)
  const ultima = ordenadas[ordenadas.length - 1]
  const completas = ordenadas.filter((h) => !h.incompleta)
  const maior = completas.reduce<HoraHistorico | null>((m, h) => (m === null || h.media > m.media ? h : m), null)
  const incompletas = ordenadas.length - completas.length
  const resumo = maior
    ? `Maior média por hora: ${maior.media.toFixed(0)}% às ${rotuloHora(maior.hora)}.`
    : 'Nenhuma hora completa ainda.'
  const descricao = `${titulo}, média por hora nas últimas 24 h. ${resumo}${incompletas > 0 ? ` ${incompletas} hora${incompletas > 1 ? 's' : ''} incompleta${incompletas > 1 ? 's' : ''}.` : ''}`

  return (
    <section className={styles.cartaoGrafico} aria-label={`${titulo}, últimas 24 h`}>
      <h3 className={styles.rotulo}>{titulo} · 24 h</h3>
      {ultima ? (
        <svg viewBox={`0 0 ${LARGURA} ${ALTURA}`} className={styles.svgGrafico} role="img" aria-label={descricao}>
          <line x1="0" x2={LARGURA} y1={BASE} y2={BASE} className={styles.eixo} />
          <line x1="0" x2={LARGURA} y1={TOPO} y2={TOPO} className={styles.eixoTracejado} />
          {ordenadas.map((h) => {
            const slot = Math.round((h.hora - (ultima.hora - 24 * 3600)) / 3600)
            const altura = Math.max(1, (Math.min(100, Math.max(0, h.media)) / 100) * (BASE - TOPO))
            return (
              <rect
                key={h.hora}
                x={slot * PASSO + 1}
                y={BASE - altura}
                width={PASSO - 2}
                height={altura}
                className={h.incompleta ? styles.barraIncompleta : styles.barra}
              >
                <title>{`${rotuloHora(h.hora)} · média ${h.media.toFixed(0)}%${h.incompleta ? ' · hora incompleta' : ''}`}</title>
              </rect>
            )
          })}
        </svg>
      ) : (
        <p className={styles.muted}>Sem histórico por hora ainda.</p>
      )}
      <p className={styles.muted}>{resumo}</p>
      <ul className={styles.legenda} aria-label="Legenda do gráfico">
        <li>
          <span className={`${styles.amostra} ${styles.amostraCompleta}`} aria-hidden="true" />
          Hora completa
        </li>
        <li>
          <span className={`${styles.amostra} ${styles.amostraIncompleta}`} aria-hidden="true" />
          Hora incompleta (poucos dados)
        </li>
        <li>Hora em andamento ou parcial não entra nas tendências.</li>
      </ul>
    </section>
  )
}
