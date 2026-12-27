import estilos from './Progresso.module.css'

interface Props {
  rotulo: string
  feitos: number
  total: number
  /** Nome dos itens no texto "X de Y …" */
  unidade?: string
}

/** Porcentagem inteira, entre 0 e 100; sem total vira 0 */
export function porcentagem(feitos: number, total: number): number {
  if (!(total > 0) || !Number.isFinite(feitos)) return 0
  return Math.min(100, Math.max(0, Math.floor((feitos / total) * 100)))
}

/** Barra com valor conhecido. O estado vai em texto ("X de Y itens · NN%"), não só na largura. */
export function BarraDeterminada({ rotulo, feitos, total, unidade = 'itens' }: Props) {
  const pct = porcentagem(feitos, total)
  const texto = `${feitos} de ${total} ${unidade}`
  return (
    <>
      <div
        className={estilos.determinada}
        role="progressbar"
        aria-label={rotulo}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct}
        aria-valuetext={`${texto}, ${pct}%`}
      >
        <i style={{ width: `${pct}%` }} />
      </div>
      <div className={estilos.textoProgresso}>
        <b>{texto}</b> · {pct}%
      </div>
    </>
  )
}
