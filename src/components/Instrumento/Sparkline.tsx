import styles from './Sparkline.module.css'

// Minigráfico da lista de componentes (mockup R2, .sp): linha 1,5 px, área a 12%, ponto na ponta
const LARGURA = 100
const ALTURA = 40
const MARGEM = 3

interface Props {
  dados: (number | null)[] // null = coleta sem dado: interrompe a linha
  maximo: number
  alerta?: 'warn' | 'crit' | false // a curva ganha a cor do estado (com texto no chip, RN13)
}

export function Sparkline({ dados, maximo, alerta = false }: Props) {
  // Sem curva a desenhar a coluna continua ocupada, para o valor não mudar de lugar
  if (dados.length < 2 || !(maximo > 0)) return <div className={styles.sp} aria-hidden="true" />

  const y = (v: number) => MARGEM + (ALTURA - 2 * MARGEM) * (1 - Math.min(1, Math.max(0, v / maximo)))
  const x = (i: number) => (i / (dados.length - 1)) * LARGURA
  const trechos: [number, number][][] = [[]]
  dados.forEach((v, i) => {
    if (v === null) trechos.push([])
    else trechos[trechos.length - 1]?.push([x(i), y(v)])
  })
  const util = trechos.filter((t) => t.length > 0)
  const linha = util.map((t) => t.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${px.toFixed(2)},${py.toFixed(2)}`).join(' ')).join(' ')
  const area = util
    .filter((t) => t.length > 1)
    .map((t) => {
      const [primeiro, ultimo] = [t[0], t[t.length - 1]]
      if (!primeiro || !ultimo) return ''
      return `${t.map(([px, py], i) => `${i === 0 ? 'M' : 'L'}${px.toFixed(2)},${py.toFixed(2)}`).join(' ')} L${ultimo[0].toFixed(2)},${ALTURA} L${primeiro[0].toFixed(2)},${ALTURA} Z`
    })
    .join(' ')
  const ultimoValor = dados[dados.length - 1]

  return (
    <div className={`${styles.sp} ${alerta === 'warn' ? styles.w : alerta === 'crit' ? styles.c : ''}`} aria-hidden="true">
      <svg viewBox={`0 0 ${LARGURA} ${ALTURA}`} preserveAspectRatio="none">
        <path className={styles.sa} d={area} />
        <path className={styles.sl} d={linha} vectorEffect="non-scaling-stroke" />
      </svg>
      {typeof ultimoValor === 'number' && <i className={styles.ed} style={{ top: `${(y(ultimoValor) / ALTURA) * 100}%` }} />}
    </div>
  )
}
