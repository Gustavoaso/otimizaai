import { useState } from 'react'
import { letraInicial, urlCapa, type JogoResumo } from '../../hooks/jogos'
import styles from './VaiRodar.module.css'

/**
 * Capa do jogo pela CDN pública do Steam (D-050). Sem código do jogo, sem rede ou com erro ao
 * carregar, fica a letra inicial. Quem usa troca o `key` por jogo, para o erro não vazar de um
 * jogo para outro.
 */
export function Capa({ jogo, grande = false }: { jogo: JogoResumo; grande?: boolean }) {
  const [falhou, setFalhou] = useState(false)
  const url = urlCapa(jogo.steam_app_id)
  const classe = grande ? styles.capaGrande : styles.capa

  if (url && !falhou) {
    // A imagem é decorativa: o nome do jogo está escrito ao lado
    return <img className={classe} src={url} alt="" loading="lazy" onError={() => setFalhou(true)} />
  }
  return (
    <span className={`${classe} ${styles.letra}`} aria-hidden="true">
      {letraInicial(jogo.nome)}
    </span>
  )
}
