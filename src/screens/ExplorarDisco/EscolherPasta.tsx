import { ChevronRight, Download, FileText, FolderOpen, FolderSearch, HardDrive, House, History, Monitor } from 'lucide-react'
import { useExplorar } from '../../hooks/explorar'
import { useMetricas } from '../../hooks/metricas'
import { AvisoLeitura, Cabecalho, Recusa } from './Comum'
import { encurtarCaminho, formatarBytes, formatarQuando, rotuloDisco } from './regras-explorar'
import styles from './ExplorarDisco.module.css'

const ICONES_ATALHO = { Início: House, Downloads: Download, 'Área de Trabalho': Monitor, Documentos: FileText } as const

export function EscolherPasta() {
  const { atalhos, recentes, erroAcao, escolherPasta, analisar } = useExplorar()
  const { discos } = useMetricas().disco
  const agora = new Date()

  return (
    <>
      <Cabecalho subtitulo="Veja o que ocupa espaço no disco. Só leitura: nada é apagado, movido ou aberto." />
      <Recusa texto={erroAcao} />

      <div className={`${styles.card} ${styles.escolher}`}>
        <div className={styles.circuloGrande}>
          <FolderSearch size={26} strokeWidth={1.5} aria-hidden="true" />
        </div>
        <div style={{ flex: 1 }}>
          <h2 className={styles.h2} style={{ fontSize: 16 }}>Escolha uma pasta para analisar</h2>
          <div className={styles.muted} style={{ marginTop: 4 }}>
            Abre o seletor de pastas do sistema. Pastas grandes levam de 10 s a alguns minutos, e você pode cancelar a
            qualquer momento.
          </div>
        </div>
        <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={() => void escolherPasta()}>
          <FolderOpen size={16} strokeWidth={1.5} aria-hidden="true" />
          Escolher pasta
        </button>
      </div>

      {atalhos.length > 0 && (
        <>
          <div className={styles.secao}>Atalhos</div>
          <div className={styles.grade4}>
            {atalhos.map((atalho) => {
              const Icone = ICONES_ATALHO[atalho.nome as keyof typeof ICONES_ATALHO] ?? FolderOpen
              return (
                <button
                  key={atalho.caminho}
                  type="button"
                  className={styles.cartaoBotao}
                  onClick={() => void analisar(atalho.caminho)}
                  aria-label={`Analisar ${atalho.nome}`}
                >
                  <Icone size={16} strokeWidth={1.5} aria-hidden="true" className={styles.secundario} />
                  <span className={styles.cartaoTexto}>
                    <span className={styles.h2}>{atalho.nome}</span>
                    <span className={styles.cartaoCaminho} style={{ display: 'block' }}>
                      {atalho.nome === 'Início' ? atalho.caminho : encurtarCaminho(atalho.caminho)}
                    </span>
                  </span>
                  <ChevronRight size={16} strokeWidth={1.5} aria-hidden="true" className={styles.suave} />
                </button>
              )
            })}
          </div>
        </>
      )}

      {discos.length > 0 && (
        <>
          <div className={styles.secao}>Discos</div>
          <div className={styles.grade3}>
            {discos.map((disco) => {
              const titulo = rotuloDisco(disco.ponto_montagem)
              const GB = 1024 ** 3
              return (
                <div key={disco.ponto_montagem} className={styles.discoCartao}>
                  <div className={styles.discoTopo}>
                    <HardDrive size={16} strokeWidth={1.5} aria-hidden="true" className={styles.secundario} />
                    <div style={{ minWidth: 0 }}>
                      <h3 className={styles.h2} style={{ fontSize: 13 }}>{titulo}</h3>
                      <div className={styles.muted} style={{ fontSize: 11 }}>
                        {[disco.nome, disco.tipo !== 'Desconhecido' ? disco.tipo : ''].filter(Boolean).join(' · ') || 'Volume'}
                      </div>
                    </div>
                    <button
                      type="button"
                      className={`${styles.botao} ${styles.pequeno}`}
                      onClick={() => void analisar(disco.ponto_montagem)}
                      aria-label={`Analisar ${titulo}`}
                    >
                      Analisar
                    </button>
                  </div>
                  <div className={styles.discoUso}>
                    <div className={`${styles.barra} ${styles.barraSec}`}>
                      <i style={{ width: `${Math.min(100, disco.uso_pct)}%` }} />
                    </div>
                    <span className={styles.discoTexto}>{disco.uso_pct.toFixed(0)}% usado</span>
                  </div>
                  <div className={styles.discoTexto}>
                    {formatarBytes(disco.usado_gb * GB)} de {formatarBytes(disco.total_gb * GB)}
                  </div>
                </div>
              )
            })}
          </div>
        </>
      )}

      {recentes.length > 0 && (
        <>
          <div className={styles.secao}>Varreduras recentes</div>
          <div className={styles.card} style={{ padding: '4px 0' }}>
            <table className={styles.tabela}>
              <tbody>
                {recentes.map((recente) => (
                  <tr key={recente.caminho}>
                    <td style={{ width: '55%' }}>
                      <button
                        type="button"
                        className={styles.linhaBotao}
                        onClick={() => void analisar(recente.caminho)}
                        aria-label={`Analisar de novo ${recente.caminho}`}
                      >
                        <History size={16} strokeWidth={1.5} aria-hidden="true" className={styles.secundario} />
                        <span className={styles.mono} style={{ fontSize: 12 }}>{recente.caminho}</span>
                      </button>
                    </td>
                    <td className={styles.muted}>{formatarQuando(recente.quando, agora)}</td>
                    <td className={`${styles.mono} ${styles.direita}`}>{formatarBytes(recente.bytes)}</td>
                    <td style={{ width: 40 }}>
                      <ChevronRight size={16} strokeWidth={1.5} aria-hidden="true" className={styles.suave} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}

      <AvisoLeitura />
    </>
  )
}
