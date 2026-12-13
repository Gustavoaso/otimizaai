import type { ReactNode } from 'react'
import { Eye, Info } from 'lucide-react'
import styles from './ExplorarDisco.module.css'

export function Cabecalho({ subtitulo, children }: { subtitulo: ReactNode; children?: ReactNode }) {
  return (
    <div className={styles.cabecalho}>
      {/* O título "Explorar disco" já está no cabeçalho do app (App.tsx): aqui só o subtítulo */}
      <div className={styles.subtitulo}>{subtitulo}</div>
      <div className={styles.acoes}>
        <span className={`${styles.chip} ${styles.chipNeutro}`}>
          <Eye size={13} strokeWidth={1.5} aria-hidden="true" />
          Só leitura
        </span>
        {children}
      </div>
    </div>
  )
}

export function AvisoLeitura() {
  return (
    <div className={styles.aviso} style={{ marginTop: 14 }}>
      <Info size={16} strokeWidth={1.5} aria-hidden="true" style={{ color: 'var(--info)' }} />
      <div className={styles.muted}>
        <b style={{ color: 'var(--text-primary)', fontWeight: 600 }}>A varredura lê só nomes, tamanhos e datas.</b>{' '}
        Nenhum arquivo é aberto, enviado ou alterado, e nada é apagado nesta tela.
      </div>
    </div>
  )
}

export function Recusa({ texto }: { texto: string | null }) {
  if (!texto) return null
  return (
    <div role="alert" className={styles.avisoAtencao} style={{ marginBottom: 12 }}>
      <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>{texto}</span>
    </div>
  )
}
