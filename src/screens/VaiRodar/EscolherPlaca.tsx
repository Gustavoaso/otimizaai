import { useState } from 'react'
import type { PlacaCatalogo } from '../../hooks/jogos'
import styles from './VaiRodar.module.css'

interface Props {
  placas: PlacaCatalogo[] | null
  onEscolher: (id: string) => void
  onCancelar: () => void
}

/** Lista das placas do catálogo, com filtro por nome; a escolhida vale como "informada por você" */
export function EscolherPlaca({ placas, onEscolher, onCancelar }: Props) {
  const [filtro, setFiltro] = useState('')
  const termo = filtro.trim().toLowerCase()
  const visiveis = (placas ?? []).filter(p => `${p.fabricante} ${p.nome}`.toLowerCase().includes(termo))

  return (
    <section className={styles.card} aria-label="Escolher a placa de vídeo">
      <h2 className={styles.h2}>Escolher a placa de vídeo</h2>
      <p className={styles.muted}>Escolha o modelo para concluir o veredito. O resultado vai dizer que a placa foi informada por você.</p>
      <input
        type="search"
        className={styles.campo}
        aria-label="Filtrar placas"
        placeholder="Filtrar, ex.: RTX 3060"
        value={filtro}
        onChange={e => setFiltro(e.target.value)}
      />
      {placas === null && <p role="status" className={styles.muted}>Carregando a lista…</p>}
      {placas !== null && placas.length === 0 && <p role="alert" className={styles.muted}>Não foi possível carregar a lista de placas.</p>}
      {placas !== null && placas.length > 0 && visiveis.length === 0 && <p className={styles.muted}>Nenhuma placa com esse nome.</p>}
      <ul className={styles.listaPlacas}>
        {visiveis.map(p => (
          <li key={p.id}>
            <button type="button" className={styles.linhaBotao} onClick={() => onEscolher(p.id)}>
              <span className={styles.gn}>{p.nome}</span>
              <span className={styles.muted}>
                {p.fabricante} · {p.vram_gb} GB · nível {p.nivel} de 10
              </span>
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={onCancelar}>
        Cancelar
      </button>
    </section>
  )
}
