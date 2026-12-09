import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import styles from './AvisoHistorico.module.css'

// Aviso fixo quando o banco do histórico não abriu no disco (RN16); sem aviso, não ocupa espaço
export function AvisoHistorico() {
  const [aviso, setAviso] = useState<string | null>(null)

  useEffect(() => {
    invoke<string | null>('get_aviso_historico')
      .then((mensagem) => setAviso(typeof mensagem === 'string' ? mensagem : null))
      .catch(() => setAviso(null))
  }, [])

  if (!aviso) return null
  return (
    <div role="alert" className={styles.aviso}>
      <span aria-hidden="true">⚠</span> <strong>Histórico indisponível.</strong> {aviso}
    </div>
  )
}
