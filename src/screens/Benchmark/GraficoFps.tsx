import { fps } from '../../hooks/benchmark'
import base from '../VaiRodar/VaiRodar.module.css'
import styles from './Benchmark.module.css'

// FPS ao vivo durante a medição (RN25). SVG próprio, como o GraficoHoras do Diagnóstico: sem biblioteca.
// Uma amostra por segundo (a mesma do número "FPS agora"). O último, o mínimo e o máximo vão em texto:
// o gráfico nunca é o único sinal.

const LARGURA = 240
const ALTURA = 72
const TOPO = 6
const BASE = ALTURA - 6

export function GraficoFps({ amostras }: { amostras: number[] }) {
  if (amostras.length === 0) {
    return (
      <section className={styles.graficoFps} aria-label="FPS ao vivo">
        <p className={base.muted}>FPS ao vivo: aguardando os primeiros quadros…</p>
      </section>
    )
  }
  const minimo = Math.min(...amostras)
  const maximo = Math.max(...amostras)
  const folga = maximo - minimo || 1
  const passo = amostras.length > 1 ? LARGURA / (amostras.length - 1) : 0
  const pontos = amostras.map((v, i) => `${(i * passo).toFixed(1)},${(BASE - ((v - minimo) / folga) * (BASE - TOPO)).toFixed(1)}`)
  const ultimo = amostras[amostras.length - 1] ?? minimo
  const resumo = `Agora ${fps(ultimo)} FPS, mínimo ${fps(minimo)} FPS, máximo ${fps(maximo)} FPS, ${amostras.length} ${amostras.length === 1 ? 'amostra' : 'amostras'}.`
  return (
    <section className={styles.graficoFps} aria-label="FPS ao vivo">
      <svg viewBox={`0 0 ${LARGURA} ${ALTURA}`} className={styles.svgFps} role="img" aria-label={`Gráfico de FPS ao vivo. ${resumo}`}>
        <line x1="0" x2={LARGURA} y1={BASE} y2={BASE} className={styles.eixoFps} />
        {amostras.length > 1 ? (
          <polyline points={pontos.join(' ')} className={styles.linhaFps} />
        ) : (
          <circle cx={LARGURA / 2} cy={(TOPO + BASE) / 2} r="3" className={styles.pontoFps} />
        )}
      </svg>
      <p className={base.muted}>FPS ao vivo · {resumo}</p>
    </section>
  )
}
