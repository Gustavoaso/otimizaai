import styles from './MetricCard.module.css'

type StatusMetrica = 'ok' | 'warn' | 'crit' | 'info'

interface MetricCardProps {
  label: string
  value: string
  status: StatusMetrica
  icon: React.ReactNode
  subValues?: Array<{ label: string; value: string }>
  chartData?: number[]
}

const COR_STATUS: Record<StatusMetrica, string> = {
  ok: 'var(--ok)',
  warn: 'var(--warn)',
  crit: 'var(--crit)',
  info: 'var(--info)',
}

const LABEL_STATUS: Record<StatusMetrica, string> = {
  ok: 'Normal',
  warn: 'Atenção',
  crit: 'Crítico',
  info: 'Info',
}

let contadorGrafico = 0

function GraficoArea({ dados, corStatus }: { dados: number[]; corStatus: string }) {
  if (dados.length < 2) return null

  // ID único para o gradiente SVG (evita colisão quando há múltiplos cards na tela)
  const gradienteId = `grad-${++contadorGrafico}`

  const largura = 100
  const altura = 60
  const max = 100
  const min = 0
  const escala = altura / (max - min)

  // Converte pontos em coordenadas SVG
  const pontos = dados.map((v, i) => {
    const x = (i / (dados.length - 1)) * largura
    const y = altura - (v - min) * escala
    return `${x},${y}`
  })

  const polylinePath = pontos.join(' ')

  // Área fechada: desce até o fundo, volta pelo eixo x
  const areaPath = [
    `M ${pontos[0]}`,
    ...pontos.slice(1).map(p => `L ${p}`),
    `L ${largura},${altura}`,
    `L 0,${altura}`,
    'Z',
  ].join(' ')

  return (
    <svg
      viewBox={`0 0 ${largura} ${altura}`}
      preserveAspectRatio="none"
      className={styles.grafico}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={gradienteId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={corStatus} stopOpacity="0.25" />
          <stop offset="100%" stopColor={corStatus} stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={areaPath} fill={`url(#${gradienteId})`} />
      <polyline
        points={polylinePath}
        fill="none"
        stroke={corStatus}
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  )
}

export function MetricCard({ label, value, status, icon, subValues, chartData }: MetricCardProps) {
  const corStatus = COR_STATUS[status]

  return (
    <div className={styles.card}>
      {/* Cabeçalho: label + dot de status + ícone */}
      <div className={styles.cabecalho}>
        <div className={styles.cabecalhoEsquerda}>
          <span
            className={styles.dotStatus}
            style={{ background: corStatus }}
            aria-label={LABEL_STATUS[status]}
            role="img"
          />
          <span className={styles.label}>{label}</span>
        </div>
        <span className={styles.icone}>{icon}</span>
      </div>

      {/* Valor principal */}
      <div className={styles.valor}>{value.toUpperCase()}</div>

      {/* Gráfico de área */}
      {chartData && chartData.length >= 2 && (
        <GraficoArea dados={chartData} corStatus={corStatus} />
      )}

      {/* Sub-valores */}
      {subValues && subValues.length > 0 && (
        <div className={styles.subValores}>
          {subValues.map(sv => (
            <div key={sv.label} className={styles.subValorItem}>
              <span className={styles.subLabel}>{sv.label}</span>
              <span className={styles.subValor}>{sv.value}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
