import { AlertTriangle, Check, CircleDot, Info, Lock, X } from 'lucide-react'
import type { ReactNode } from 'react'
import styles from './Otimizacoes.module.css'

type Tom = 'ok' | 'aviso' | 'critico' | 'info' | 'neutro'

const CLASSE: Record<Tom, string> = {
  ok: `${styles.chipOk}`,
  aviso: `${styles.chipAviso}`,
  critico: `${styles.chipCritico}`,
  info: `${styles.chipInfo}`,
  neutro: `${styles.chipNeutro}`,
}

const ICONE: Record<Tom, ReactNode> = {
  ok: <Check size={12} aria-hidden="true" />,
  aviso: <AlertTriangle size={12} aria-hidden="true" />,
  critico: <X size={12} aria-hidden="true" />,
  info: <Info size={12} aria-hidden="true" />,
  neutro: <CircleDot size={12} aria-hidden="true" />,
}

/** Estado sempre com ícone e texto, nunca só cor (RN13) */
export function Chip({ tom, children, bloqueado = false, icone }: { tom: Tom; children: ReactNode; bloqueado?: boolean; icone?: ReactNode }) {
  return (
    <span className={`${styles.chip} ${CLASSE[tom]}`}>
      {icone ?? (bloqueado ? <Lock size={12} aria-hidden="true" /> : ICONE[tom])}
      {children}
    </span>
  )
}
