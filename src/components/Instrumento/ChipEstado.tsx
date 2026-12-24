import { CircleCheck, CircleMinus, OctagonAlert, TriangleAlert } from 'lucide-react'
import styles from './ChipEstado.module.css'

// Estado nunca só por cor (RN13): cada nível tem forma de ícone própria e texto
export type NivelChip = 'ok' | 'warn' | 'crit' | 'neutro'

const ICONES = {
  ok: CircleCheck,
  warn: TriangleAlert,
  crit: OctagonAlert,
  neutro: CircleMinus,
} as const

export function ChipEstado({ nivel, texto, className }: { nivel: NivelChip; texto: string; className?: string }) {
  const Icone = ICONES[nivel]
  const variante = nivel === 'warn' ? styles.warn : nivel === 'crit' ? styles.crit : ''
  return (
    <span className={`${styles.tag} ${variante} ${className ?? ''}`}>
      <Icone size={12} strokeWidth={1.9} aria-hidden="true" />
      {texto}
    </span>
  )
}
