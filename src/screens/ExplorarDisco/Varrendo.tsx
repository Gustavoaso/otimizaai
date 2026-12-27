import { Check, Clock, FolderSearch, LoaderCircle, X } from 'lucide-react'
import { useExplorar, type MaiorParcial } from '../../hooks/explorar'
import { Cabecalho, Recusa } from './Comum'
import { formatarBytes, formatarCronometro, formatarInteiro } from './regras-explorar'
import { BarraIndeterminada, classeGirar } from '../../components/Progresso/BarraIndeterminada'
import styles from './ExplorarDisco.module.css'

const SITUACAO_PARCIAL: Record<MaiorParcial['situacao'], { texto: string; classe: string; Icone: typeof Check; gira?: boolean }> = {
  lendo: { texto: 'Lendo…', classe: styles.chipInfo ?? '', Icone: LoaderCircle, gira: true },
  concluida: { texto: 'Concluída', classe: styles.chipOk ?? '', Icone: Check },
  na_fila: { texto: 'Na fila', classe: styles.chipNeutro ?? '', Icone: Clock },
}

export function Varrendo({ caminho }: { caminho: string }) {
  const { fase, cancelar, erroAcao } = useExplorar()
  const progresso = fase.tipo === 'varrendo' ? fase.progresso : null
  const percentual = progresso?.percentual ?? null
  const arredondado = percentual === null ? null : Math.round(percentual)

  return (
    <>
      <Cabecalho
        subtitulo={
          <>
            Varrendo <span className={styles.mono}>{caminho}</span> · pode continuar usando o app, a varredura segue em
            segundo plano.
          </>
        }
      />
      <Recusa texto={erroAcao} />

      <div className={`${styles.card} ${styles.varrendo}`}>
        <div className={styles.varrendoTopo}>
          <div className={styles.circulo}>
            <FolderSearch size={22} strokeWidth={1.5} aria-hidden="true" />
          </div>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div className={styles.varrendoTitulo}>
              <h2 className={styles.h2} style={{ fontSize: 16 }}>Varrendo…</h2>
              <span className={`${styles.mono} ${styles.muted}`} aria-label="Tempo decorrido">
                {formatarCronometro(progresso?.segundos ?? 0)}
              </span>
            </div>
            <div className={styles.atual} title={progresso?.atual ?? caminho}>{progresso?.atual ?? caminho}</div>
          </div>
          <button type="button" className={styles.botao} onClick={cancelar}>
            <X size={15} strokeWidth={1.5} aria-hidden="true" />
            Cancelar
          </button>
        </div>

        <div className={styles.linhaProgresso}>
          {arredondado === null ? (
            <BarraIndeterminada solta rotulo="Progresso da varredura" textoValor="Sem estimativa" />
          ) : (
            <div
              className={styles.progresso}
              role="progressbar"
              aria-label="Progresso da varredura"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={arredondado}
              aria-valuetext={`${arredondado}%`}
            >
              <i style={{ width: `${arredondado}%` }} />
            </div>
          )}
          <span className={styles.percentualGrande}>{arredondado === null ? '—' : `${arredondado}%`}</span>
        </div>
        <div className={styles.muted} style={{ marginTop: 6 }}>
          {progresso?.disco_usado_bytes
            ? `Estimativa pelo espaço usado do disco (${formatarBytes(progresso.disco_usado_bytes)}). O percentual pode variar até o fim.`
            : 'Sem estimativa de percentual: o disco desta pasta não foi identificado. A varredura segue normalmente.'}
        </div>

        <div className={styles.numeros}>
          {[
            ['Itens lidos', formatarInteiro(progresso?.itens ?? 0)],
            ['Tamanho encontrado', formatarBytes(progresso?.bytes ?? 0)],
            ['Velocidade', `${formatarInteiro(progresso?.itens_por_segundo ?? 0)}/s`],
            ['Pastas ignoradas', formatarInteiro(progresso?.ignoradas ?? 0)],
          ].map(([rotulo, valor]) => (
            <div key={rotulo} className={styles.numero}>
              <span className={styles.eyebrow}>{rotulo}</span>
              <span className={styles.numeroValor}>{valor}</span>
            </div>
          ))}
        </div>
      </div>

      <div className={styles.secao}>Maiores até agora</div>
      <div className={styles.card} style={{ padding: '4px 0' }}>
        <table className={styles.tabela}>
          <thead>
            <tr>
              <th style={{ paddingTop: 10 }}>Nome</th>
              <th>Tamanho até agora</th>
              <th style={{ width: '36%' }}>Situação</th>
            </tr>
          </thead>
          <tbody>
            {(progresso?.maiores ?? []).map((maior) => {
              const { texto, classe, Icone, gira } = SITUACAO_PARCIAL[maior.situacao]
              return (
                <tr key={maior.nome}>
                  <td><b style={{ fontWeight: 600 }}>{maior.nome}</b></td>
                  <td className={styles.mono}>{maior.bytes > 0 || maior.situacao !== 'na_fila' ? formatarBytes(maior.bytes) : '—'}</td>
                  <td>
                    <span className={`${styles.chip} ${classe}`}>
                      <Icone size={12} strokeWidth={1.5} className={gira ? classeGirar : undefined} aria-hidden="true" />
                      {texto}
                    </span>
                  </td>
                </tr>
              )
            })}
            {!progresso && (
              <tr>
                <td colSpan={3} className={styles.muted}>Lendo a pasta escolhida…</td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </>
  )
}
