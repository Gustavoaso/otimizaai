import { ArrowDown, Cloud, CircleDashed, Files, Folder, Lock } from 'lucide-react'
import type { Entrada } from '../../hooks/explorar'
import { formatarBytes, formatarInteiro } from './regras-explorar'
import styles from './ExplorarDisco.module.css'

// Só pasta lida (inteira ou em parte) e com conteúdo pode ser aberta
export const podeAbrir = (e: Entrada) =>
  e.tipo === 'pasta' && e.id !== null && (e.situacao === 'completa' || e.situacao === 'parcial')

interface Props {
  entradas: Entrada[]
  selecionado: number | null
  aoSelecionar: (id: number | null) => void
  aoAbrir: (id: number) => void
}

function Situacao({ entrada }: { entrada: Entrada }) {
  switch (entrada.situacao) {
    case 'nuvem':
      return <span className={`${styles.chip} ${styles.chipNeutro}`} style={{ marginLeft: 4 }}>Nuvem · não analisada</span>
    case 'sem_acesso':
      return (
        <span className={`${styles.chip} ${styles.chipAviso}`} style={{ marginLeft: 4 }}>
          <Lock size={12} strokeWidth={1.5} aria-hidden="true" />
          Sem acesso
        </span>
      )
    case 'nao_analisada':
      return (
        <span className={`${styles.chip} ${styles.chipNeutro}`} style={{ marginLeft: 4 }}>
          <CircleDashed size={12} strokeWidth={1.5} aria-hidden="true" />
          Não analisada
        </span>
      )
    default:
      return <span className={`${styles.itensLinha}`}>{formatarInteiro(entrada.itens)}</span>
  }
}

const OBSERVACAO = {
  nuvem: 'somente leitura',
  sem_acesso: 'protegida pelo sistema',
  nao_analisada: 'cancelada antes',
} as const

export function ListaPastas({ entradas, selecionado, aoSelecionar, aoAbrir }: Props) {
  return (
    <table className={styles.tabela} aria-label="Pastas por tamanho">
      <thead>
        <tr>
          <th scope="col" style={{ paddingTop: 2 }}>Nome</th>
          <th scope="col" className={styles.direita} style={{ color: 'var(--text-primary)' }}>
            <span style={{ display: 'inline-flex', gap: 4, alignItems: 'center' }}>
              <ArrowDown size={12} strokeWidth={1.5} aria-hidden="true" />
              Tamanho
            </span>
          </th>
          <th scope="col" style={{ width: 150 }}>% da pasta</th>
        </tr>
      </thead>
      <tbody>
        {entradas.map((entrada, i) => {
          const chave = entrada.id ?? -1 - i
          const Icone =
            entrada.situacao === 'nuvem' ? Cloud : entrada.tipo === 'arquivos_soltos' ? Files : Folder
          const abrir = podeAbrir(entrada)
          const lida = entrada.situacao === 'completa' || entrada.situacao === 'parcial'
          return (
            <tr
              key={chave}
              className={selecionado === entrada.id && entrada.id !== null ? styles.selecionada : undefined}
              onMouseEnter={() => aoSelecionar(entrada.id)}
              aria-selected={selecionado === entrada.id && entrada.id !== null ? true : undefined}
            >
              <td>
                <div className={styles.nomeLinha}>
                  <Icone size={16} strokeWidth={1.5} aria-hidden="true" className={styles.secundario} />
                  {abrir && entrada.id !== null ? (
                    <button
                      type="button"
                      className={styles.linhaBotao}
                      onClick={() => aoAbrir(entrada.id as number)}
                      onFocus={() => aoSelecionar(entrada.id)}
                      aria-label={`Abrir ${entrada.nome}`}
                    >
                      {entrada.nome}
                    </button>
                  ) : (
                    <span className={styles.nomeSemLink}>{entrada.nome}</span>
                  )}
                  <Situacao entrada={entrada} />
                </div>
              </td>
              <td className={`${styles.mono} ${styles.direita}`}>
                {lida ? `${entrada.situacao === 'parcial' ? '≥ ' : ''}${formatarBytes(entrada.bytes)}` : '—'}
              </td>
              <td>
                {lida ? (
                  <div className={styles.percentualLinha}>
                    <div className={styles.barra}>
                      <i style={{ width: `${Math.min(100, Math.round(entrada.percentual))}%` }} />
                    </div>
                    <span className={styles.mono}>{Math.round(entrada.percentual)}%</span>
                  </div>
                ) : (
                  <span className={styles.muted}>
                    {OBSERVACAO[entrada.situacao as keyof typeof OBSERVACAO]}
                  </span>
                )}
              </td>
            </tr>
          )
        })}
      </tbody>
    </table>
  )
}
