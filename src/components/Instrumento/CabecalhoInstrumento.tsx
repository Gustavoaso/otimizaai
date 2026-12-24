import { ArrowLeft } from 'lucide-react'
import styles from './CabecalhoInstrumento.module.css'

// Cabeçalho das telas da direção "Instrumento" (mockup R2, .hd): voltar opcional, título,
// subtítulo, estado da coleta e janela do gráfico.
interface Props {
  titulo: string
  subtitulo: string
  coleta: string
  janelas: { id: string; rotulo: string }[]
  janelaAtiva: number
  aoEscolherJanela: (indice: number) => void
  aoVoltar?: (() => void) | undefined
  rotuloVoltar?: string
}

export function CabecalhoInstrumento({ titulo, subtitulo, coleta, janelas, janelaAtiva, aoEscolherJanela, aoVoltar, rotuloVoltar = 'Voltar' }: Props) {
  return (
    <header className={styles.hd}>
      {aoVoltar && (
        <button type="button" className={styles.back} aria-label={rotuloVoltar} onClick={aoVoltar}>
          <ArrowLeft size={15} strokeWidth={1.9} aria-hidden="true" />
        </button>
      )}
      <h1>{titulo}</h1>
      <span className={styles.sub}>{subtitulo}</span>
      <div className={styles.spl}>
        <span className={styles.live}>
          <i aria-hidden="true" />
          {coleta}
        </span>
        <div className={styles.seg} role="group" aria-label="Janela do gráfico">
          {janelas.map((j, i) => (
            <button key={j.id} type="button" aria-pressed={i === janelaAtiva} className={i === janelaAtiva ? styles.segOn : ''} onClick={() => aoEscolherJanela(i)}>
              {j.rotulo}
            </button>
          ))}
        </div>
      </div>
    </header>
  )
}
