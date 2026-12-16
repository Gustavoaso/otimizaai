import { ChevronDown, ChevronRight, Info, OctagonAlert, TriangleAlert, ArrowRight } from 'lucide-react'
import { ROTULO_GRAVIDADE, type Achado, type Gravidade } from '../../hooks/diagnostico'
import { formatarMemoria } from '../../hooks/otimizacoes'
import styles from './Diagnostico.module.css'

const ICONE: Record<Gravidade, React.ReactNode> = {
  critico: <OctagonAlert size={14} strokeWidth={2} aria-hidden="true" />,
  atencao: <TriangleAlert size={14} strokeWidth={2} aria-hidden="true" />,
  info: <Info size={14} strokeWidth={2} aria-hidden="true" />,
}

export const CLASSE: Record<Gravidade, string> = { critico: styles.critico ?? '', atencao: styles.atencao ?? '', info: styles.info ?? '' }

// Gravidade sempre com símbolo e texto, nunca só cor (RN13)
export function EtiquetaGravidade({ gravidade }: { gravidade: Gravidade }) {
  return (
    <span className={`${styles.etiqueta} ${CLASSE[gravidade]}`}>
      {ICONE[gravidade]}
      {ROTULO_GRAVIDADE[gravidade]}
    </span>
  )
}

interface Props {
  achado: Achado
  aberto: boolean
  onAlternar: () => void
  onNavegar: (id: string) => void
}

export function CartaoAchado({ achado, aberto, onAlternar, onNavegar }: Props) {
  const idCorpo = `achado-${achado.id}`
  return (
    <li className={`${styles.cartao} ${CLASSE[achado.gravidade]}`}>
      <button type="button" className={styles.cabecalhoAchado} aria-expanded={aberto} aria-controls={aberto ? idCorpo : undefined} onClick={onAlternar}>
        {aberto ? <ChevronDown size={16} aria-hidden="true" /> : <ChevronRight size={16} aria-hidden="true" />}
        <EtiquetaGravidade gravidade={achado.gravidade} />
        <span className={styles.tituloAchado}>{achado.titulo}</span>
      </button>

      {aberto && (
        <div id={idCorpo} className={styles.corpo}>
          <div>
            <h3 className={styles.rotulo}>Evidência</h3>
            <ul className={styles.evidencia}>
              {achado.evidencia.map((linha) => (
                <li key={linha}>{linha}</li>
              ))}
            </ul>
          </div>

          <div>
            <h3 className={styles.rotulo}>
              Causa provável <span className={styles.hipotese}>hipótese</span>
            </h3>
            <p className={styles.texto}>{achado.causa}</p>
            {achado.observacao && <p className={styles.muted}>{achado.observacao}</p>}
          </div>

          {achado.consumidores && (
            <div>
              <h3 className={styles.rotulo}>Maiores consumidores de memória</h3>
              {achado.consumidores.length === 0 ? (
                <p className={styles.muted}>Não foi possível ler os programas agora. Abra Liberar RAM para ver a lista.</p>
              ) : (
                <ol className={styles.consumidores}>
                  {achado.consumidores.map((c) => (
                    <li key={c.nome}>
                      <span>{c.nome}</span>
                      <span className={styles.mono}>{formatarMemoria(c.bytes)}</span>
                    </li>
                  ))}
                </ol>
              )}
            </div>
          )}

          {achado.recomendacao && (
            <div>
              <button type="button" className={styles.botao} onClick={() => onNavegar(achado.recomendacao!.tela)}>
                {achado.recomendacao.rotulo}
                <ArrowRight size={14} aria-hidden="true" />
              </button>
            </div>
          )}
        </div>
      )}
    </li>
  )
}
