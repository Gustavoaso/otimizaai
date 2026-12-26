import type { LucideIcon } from 'lucide-react'
import { ChipEstado, type NivelChip } from '../../components/Instrumento/ChipEstado'
import { Segmentos } from '../../components/Instrumento/Segmentos'
import { Sparkline } from '../../components/Instrumento/Sparkline'
import { EstadoLeituraSensores } from './EstadoLeituraSensores'
import styles from './ListaComponentes.module.css'

// Uma linha da lista "Componentes" (mockup R2, .row). Sem `pct` e sem `valor` é a linha sem leitura:
// ícone tracejado, motivo curto e "Sem leitura" no lugar do valor.
export interface LinhaComponente {
  id: string
  nome: string
  Icone: LucideIcon
  nivel: NivelChip
  estado: string
  detalhe: string
  pct: number | null
  /** Barra sem faixa de atenção/crítico (rede) */
  semFaixas?: boolean
  serie: (number | null)[]
  maximoSerie: number
  alerta: 'warn' | 'crit' | false
  valor: { texto: string; unidade: string } | null
  semLeitura: string
}

export function ListaComponentes({ linhas }: { linhas: LinhaComponente[] }) {
  return (
    <section className={`${styles.card} ${styles.lc}`} aria-label="Componentes">
      <h2>
        Componentes<span>{linhas.length} monitorados</span>
      </h2>
      <ul className={styles.lista}>
        {linhas.map((l) => {
          const semLeitura = l.valor === null
          return (
            <li key={l.id} className={`${styles.row} ${semLeitura ? styles.na : ''}`}>
              <span className={styles.isq}>
                <l.Icone size={15} strokeWidth={1.9} aria-hidden="true" />
              </span>
              <div className={styles.nm}>
                <b>
                  {l.nome}
                  <ChipEstado nivel={l.nivel} texto={l.estado} />
                </b>
                {l.pct !== null && !semLeitura && (
                  <Segmentos pct={l.pct} total={20} tamanho="linha" semFaixas={l.semFaixas ?? false} rotulo={`${l.nome}: ${Math.round(l.pct)}%`} />
                )}
                <em>{l.detalhe}</em>
              </div>
              {semLeitura ? <span /> : <Sparkline dados={l.serie} maximo={l.maximoSerie} alerta={l.alerta} />}
              <div className={styles.val}>
                {l.valor ? (
                  <>
                    {l.valor.texto}
                    <small>{l.valor.unidade}</small>
                  </>
                ) : (
                  l.semLeitura
                )}
              </div>
            </li>
          )
        })}
      </ul>
      <EstadoLeituraSensores />
    </section>
  )
}
