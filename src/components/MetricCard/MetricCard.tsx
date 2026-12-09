import { AreaSvg, type Ponto } from '../AreaSvg/AreaSvg'
import styles from './MetricCard.module.css'

export type StatusMetrica = 'ok' | 'warn' | 'crit' | 'info' | 'sem-leitura'

interface MetricCardProps {
  label: string
  value: string
  status: StatusMetrica
  icon: React.ReactNode
  subValues?: Array<{ label: string; value: string }>
  chartData?: (number | null)[] // null = coleta sem dado
  maximo?: number // topo do gráfico; o padrão serve para percentuais
}

const COR_STATUS: Record<StatusMetrica, string> = {
  ok: 'var(--ok)',
  warn: 'var(--warn)',
  crit: 'var(--crit)',
  info: 'var(--info)',
  'sem-leitura': 'var(--text-secondary)',
}

const LABEL_STATUS: Record<StatusMetrica, string> = {
  ok: 'Normal',
  warn: 'Atenção',
  crit: 'Crítico',
  info: 'Info',
  'sem-leitura': 'Sem leitura',
}

function GraficoArea({ dados, corStatus, maximo }: { dados: (number | null)[]; corStatus: string; maximo: number }) {
  if (dados.length < 2) return null

  const largura = 100
  const altura = 60

  // Cada null fecha o trecho atual, sem perder a posição no eixo x
  const segmentos: Ponto[][] = [[]]
  dados.forEach((v, i) => {
    if (v === null) segmentos.push([])
    else segmentos[segmentos.length - 1]?.push([(i / (dados.length - 1)) * largura, altura - v * (altura / maximo)])
  })

  return (
    <AreaSvg
      segmentos={segmentos}
      largura={largura}
      altura={altura}
      cor={corStatus}
      className={styles.grafico}
    />
  )
}

export function MetricCard({ label, value, status, icon, subValues, chartData, maximo = 100 }: MetricCardProps) {
  const corStatus = COR_STATUS[status]

  return (
    <div className={styles.card}>
      {/* Cabeçalho: label + estado por extenso (RN13) + ícone */}
      <div className={styles.cabecalho}>
        <div className={styles.cabecalhoEsquerda}>
          <span
            className={styles.dotStatus}
            style={{ background: corStatus }}
            aria-hidden="true"
          />
          <span className={styles.label}>{label}</span>
        </div>
        <div className={styles.cabecalhoDireita}>
          <span className={styles.estado}>{LABEL_STATUS[status]}</span>
          <span className={styles.icone}>{icon}</span>
        </div>
      </div>

      {/* Valor principal */}
      <div className={styles.valor}>{value.toUpperCase()}</div>

      {/* Gráfico de área */}
      {chartData && chartData.length >= 2 && (
        <GraficoArea dados={chartData} corStatus={corStatus} maximo={maximo} />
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
