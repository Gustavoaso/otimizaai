import { useEffect, useRef, type ReactNode } from 'react'
import styles from './Limpeza.module.css'

interface Props {
  titulo: string
  children: ReactNode
  rotuloConfirmar: string
  /** Apagar de vez: o botão é só contorno vermelho e o foco começa em Cancelar (RN23b.8) */
  destrutiva?: boolean
  onConfirmar: () => void
  onCancelar: () => void
}

export function Confirmacao({ titulo, children, rotuloConfirmar, destrutiva = false, onConfirmar, onCancelar }: Props) {
  const cancelar = useRef<HTMLButtonElement>(null)
  const confirmar = useRef<HTMLButtonElement>(null)

  // PREMISSA: ao mover para a lixeira (tem Desfazer) o foco começa em Mover; ao apagar de vez, em Cancelar
  useEffect(() => {
    ;(destrutiva ? cancelar : confirmar).current?.focus()
  }, [destrutiva])

  return (
    <div className={styles.fundo}>
      <div
        className={styles.modal}
        role="dialog"
        aria-modal="true"
        aria-labelledby="limpeza-confirmacao-titulo"
        onKeyDown={e => e.key === 'Escape' && onCancelar()}
      >
        <h2 id="limpeza-confirmacao-titulo" className={styles.modalTitulo}>
          {titulo}
        </h2>
        {children}
        <div className={styles.modalAcoes}>
          <button ref={cancelar} type="button" className={styles.botao} onClick={onCancelar}>
            Cancelar
          </button>
          <button
            ref={confirmar}
            type="button"
            className={`${styles.botao} ${destrutiva ? styles.perigo : styles.primario}`}
            onClick={onConfirmar}
          >
            {rotuloConfirmar}
          </button>
        </div>
      </div>
    </div>
  )
}
