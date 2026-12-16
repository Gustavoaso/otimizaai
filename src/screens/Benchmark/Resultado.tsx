import { ArrowDown, ArrowUp, CircleCheck, CircleHelp, CircleX, Minus } from 'lucide-react'
import {
  ROTULO_VEREDICTO_MEDICAO,
  dataCurta,
  fps,
  ms,
  textoVariacao,
  variacaoPct,
  veredictoDaMedicao,
  type JogoBenchmark,
  type Medicao,
  type VeredictoMedicao,
} from '../../hooks/benchmark'
import { Passos } from './Guia'
import base from '../VaiRodar/VaiRodar.module.css'
import styles from './Benchmark.module.css'

const LARGURA = 600
const ALTURA = 120
const MS_REFERENCIA = 16.7

function pontos(serie: number[], teto: number): string {
  if (serie.length === 0) return ''
  const passo = serie.length > 1 ? LARGURA / (serie.length - 1) : 0
  return serie.map((v, i) => `${(i * passo).toFixed(1)},${(ALTURA - (v / teto) * ALTURA).toFixed(1)}`).join(' ')
}

/** Frame time ao longo da medição: antes tracejado e depois cheio, para não depender só da cor */
function GraficoFrameTime({ antes, depois }: { antes: Medicao; depois: Medicao }) {
  const teto = Math.max(MS_REFERENCIA * 1.5, ...antes.serie_ms, ...depois.serie_ms) * 1.1
  const yRef = ALTURA - (MS_REFERENCIA / teto) * ALTURA
  return (
    <>
      <svg className={styles.grafico} viewBox={`0 0 ${LARGURA} ${ALTURA}`} preserveAspectRatio="none" role="img" aria-label="Frame time ao longo da medição, antes e depois; menor é melhor">
        <line x1="0" x2={LARGURA} y1={yRef} y2={yRef} stroke="var(--border)" strokeDasharray="2 4" />
        <polyline points={pontos(antes.serie_ms, teto)} fill="none" stroke="var(--text-secondary)" strokeWidth="2" strokeDasharray="6 4" vectorEffect="non-scaling-stroke" />
        <polyline points={pontos(depois.serie_ms, teto)} fill="none" stroke="var(--text-primary)" strokeWidth="2" vectorEffect="non-scaling-stroke" />
      </svg>
      <div className={styles.legendaGrafico}>
        <span><span className={`${styles.traco} ${styles.tracoTracejado}`} aria-hidden="true" />Antes</span>
        <span><span className={`${styles.traco} ${styles.tracoCheio}`} aria-hidden="true" />Depois</span>
        <span>{ms(MS_REFERENCIA)} ms = 60 FPS · menor é melhor</span>
      </div>
    </>
  )
}

function IconeVeredicto({ v }: { v: VeredictoMedicao }) {
  const p = { size: 14, strokeWidth: 2, 'aria-hidden': true as const }
  if (v === 'melhorou') return <CircleCheck {...p} />
  return v === 'piorou' ? <CircleX {...p} /> : <CircleHelp {...p} />
}

/** `maiorEMelhor`: FPS sobe = melhor; frame time sobe = pior */
function Metrica({ rotulo, antes, depois, unidade, formato, maiorEMelhor }: { rotulo: string; antes: number; depois: number; unidade: string; formato: (n: number) => string; maiorEMelhor: boolean }) {
  const pct = variacaoPct(antes, depois)
  const melhor = pct !== null && (maiorEMelhor ? pct > 0 : pct < 0)
  const Seta = pct === null || Math.round(pct) === 0 ? Minus : pct > 0 ? ArrowUp : ArrowDown
  return (
    <div className={styles.metrica}>
      <div className={base.eyebrow}>{rotulo}</div>
      <div className={styles.valores}>
        <span className={styles.antes}>
          <span className={base.somenteLeitor}>Antes: </span>
          {formato(antes)}
        </span>
        <span className={styles.depois}>
          <span className={base.somenteLeitor}>Depois: </span>
          {formato(depois)}
        </span>
        <span className={styles.unidade}>{unidade}</span>
      </div>
      <span className={`${base.chip} ${pct === null || Math.round(pct) === 0 ? base.chipNeutro : melhor ? base.chipOk : base.chipAviso}`}>
        <Seta size={12} strokeWidth={2} aria-hidden="true" />
        {textoVariacao(pct)}
        {pct !== null && Math.round(pct) !== 0 && <span> ({melhor ? 'melhor' : 'pior'})</span>}
      </span>
    </div>
  )
}

/** Estados 5 e 10: antes × depois com três números e o gráfico */
export function ResultadoAntesDepois({ jogo, antes, depois, onMedirDeNovo, onOtimizacoes }: { jogo: JogoBenchmark; antes: Medicao; depois: Medicao; onMedirDeNovo: () => void; onOtimizacoes: () => void }) {
  const veredicto = veredictoDaMedicao({ antes, depois })
  return (
    <section className={base.card} aria-label="Resultado antes e depois">
      <Passos atual="fim" />
      <div className={styles.cabecalhoLista}>
        <div>
          <div className={base.gn}>{jogo.nome}</div>
          <div className={base.muted}>
            {dataCurta(depois.criado_em)} · {depois.duracao_s} s por medição
          </div>
        </div>
        {veredicto && (
          <span className={`${base.chip} ${veredicto === 'melhorou' ? base.chipOk : veredicto === 'piorou' ? base.chipCritico : base.chipNeutro}`}>
            <IconeVeredicto v={veredicto} />
            {ROTULO_VEREDICTO_MEDICAO[veredicto]}
          </span>
        )}
      </div>
      <div className={styles.metricas}>
        <Metrica rotulo="Média" antes={antes.media_fps} depois={depois.media_fps} unidade="FPS" formato={fps} maiorEMelhor />
        <Metrica rotulo="1% low" antes={antes.low1_fps} depois={depois.low1_fps} unidade="FPS" formato={fps} maiorEMelhor />
        <Metrica rotulo="Frame time" antes={antes.frame_time_ms} depois={depois.frame_time_ms} unidade="ms" formato={ms} maiorEMelhor={false} />
      </div>
      <div className={base.eyebrow}>Frame time ao longo da medição</div>
      <GraficoFrameTime antes={antes} depois={depois} />
      <div className={base.acoes}>
        <button type="button" className={base.botao} onClick={onMedirDeNovo}>
          Medir de novo
        </button>
        <button type="button" className={base.botao} onClick={onOtimizacoes}>
          Ver otimizações aplicadas
        </button>
      </div>
    </section>
  )
}
