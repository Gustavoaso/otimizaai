import styles from './Segmentos.module.css'

// Barra segmentada da direção "Instrumento" (docs/visual.md): neutra até 70%, atenção de 70% a 90%,
// crítico acima. O estado por extenso fica no chip de quem usa a barra (RN13).
export type TamanhoSegmentos = 'grande' | 'linha' | 'thread'

export function segmentosPreenchidos(pct: number, total: number): number {
  if (!Number.isFinite(pct)) return 0
  return Math.min(total, Math.max(0, Math.round((pct / 100) * total)))
}

export function faixaDoSegmento(indice: number, total: number): 'neutro' | 'atencao' | 'critico' {
  const ate = ((indice + 1) / total) * 100
  if (ate > 90) return 'critico'
  if (ate > 70) return 'atencao'
  return 'neutro'
}

interface Props {
  pct: number
  total: number
  tamanho: TamanhoSegmentos
  // Barra sem estado de uso (nota geral, rede): nunca amarela nem vermelha
  semFaixas?: boolean
  rotulo: string
}

export function Segmentos({ pct, total, tamanho, semFaixas = false, rotulo }: Props) {
  const ligados = segmentosPreenchidos(pct, total)
  return (
    <div
      className={`${styles.segs} ${styles[tamanho]}`}
      style={{ gridTemplateColumns: `repeat(${total}, 1fr)` }}
      role="img"
      aria-label={rotulo}
    >
      {Array.from({ length: total }, (_, i) => {
        const faixa = semFaixas ? 'neutro' : faixaDoSegmento(i, total)
        const classe = i >= ligados ? '' : faixa === 'critico' ? styles.c : faixa === 'atencao' ? styles.w : styles.on
        return <i key={i} className={classe} />
      })}
    </div>
  )
}
