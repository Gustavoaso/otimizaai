import type { ReactNode } from 'react'
import styles from './Otimizacoes.module.css'

interface Props {
  icone: ReactNode
  titulo: string
  children?: ReactNode
  /** `status` para carregando e medindo; `alert` para erro */
  papel?: 'status' | 'alert'
  /** Texto de apoio abaixo do título */
  texto?: string
}

// Estado de tela inteira (carregando, vazio, erro, medindo), igual ao da Limpeza
export function Centro({ icone, titulo, texto, papel, children }: Props) {
  return (
    <div className={styles.centro} role={papel === 'status' ? 'status' : undefined}>
      <span className={styles.circulo}>{icone}</span>
      <h2 className={styles.h2}>{titulo}</h2>
      {texto && (
        <p role={papel === 'alert' ? 'alert' : undefined} className={styles.muted}>
          {texto}
        </p>
      )}
      {children}
    </div>
  )
}
