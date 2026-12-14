import { useEffect, useId, useRef, type ReactNode } from 'react'
import styles from './Otimizacoes.module.css'

const SELETOR_FOCAVEL = 'button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'

interface Props {
  titulo: string
  children: ReactNode
  rotuloConfirmar: string
  /** Ação sem volta (fechar programas): contorno vermelho e o foco começa em Cancelar */
  destrutiva?: boolean
  onConfirmar: () => void
  onCancelar: () => void
}

export function Confirmacao({ titulo, children, rotuloConfirmar, destrutiva = false, onConfirmar, onCancelar }: Props) {
  const cancelar = useRef<HTMLButtonElement>(null)
  const confirmar = useRef<HTMLButtonElement>(null)
  const caixa = useRef<HTMLDivElement>(null)
  const idTitulo = useId()

  // Ao fechar, o foco volta a quem abriu (lido antes de o foco inicial entrar na caixa)
  useEffect(() => {
    const quemAbriu = document.activeElement
    return () => {
      if (quemAbriu instanceof HTMLElement && quemAbriu.isConnected) quemAbriu.focus()
    }
  }, [])

  // Esc e Tab valem com a caixa aberta, mesmo com o foco fora dela; Tab não sai da caixa
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onCancelar()
        return
      }
      if (e.key !== 'Tab' || !caixa.current) return
      const focaveis = caixa.current.querySelectorAll<HTMLElement>(SELETOR_FOCAVEL)
      const primeiro = focaveis[0]
      const ultimo = focaveis[focaveis.length - 1]
      if (!primeiro || !ultimo) return
      const dentro = caixa.current.contains(document.activeElement)
      if (e.shiftKey && (!dentro || document.activeElement === primeiro)) {
        e.preventDefault()
        ultimo.focus()
      } else if (!e.shiftKey && (!dentro || document.activeElement === ultimo)) {
        e.preventDefault()
        primeiro.focus()
      }
    }
    document.addEventListener('keydown', aoTeclar)
    return () => document.removeEventListener('keydown', aoTeclar)
  }, [onCancelar])

  // PREMISSA: com Desfazer o foco começa no botão de confirmar; sem volta (destrutiva), em Cancelar
  useEffect(() => {
    ;(destrutiva ? cancelar : confirmar).current?.focus()
  }, [destrutiva])

  return (
    <div className={styles.fundo}>
      <div
        ref={caixa}
        className={styles.modal}
        role="dialog"
        aria-modal="true"
        aria-labelledby={idTitulo}
      >
        <h2 id={idTitulo} className={styles.modalTitulo}>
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
