import { useState } from 'react'
import {
  ArrowUp,
  ChevronRight,
  Columns2,
  ExternalLink,
  FolderSearch,
  HardDrive,
  List,
  Map as IconeMapa,
  Play,
  RotateCcw,
  TriangleAlert,
} from 'lucide-react'
import { useExplorar } from '../../hooks/explorar'
import { Cabecalho, Recusa } from './Comum'
import { ListaPastas } from './ListaPastas'
import { MapaPastas } from './MapaPastas'
import { formatarBytes, formatarCronometro, formatarDuracao, formatarInteiro } from './regras-explorar'
import styles from './ExplorarDisco.module.css'

type Modo = 'dividido' | 'lista' | 'mapa'

const MODOS: { id: Modo; rotulo: string; Icone: typeof List }[] = [
  { id: 'dividido', rotulo: 'Dividido', Icone: Columns2 },
  { id: 'lista', rotulo: 'Lista', Icone: List },
  { id: 'mapa', rotulo: 'Mapa', Icone: IconeMapa },
]

// Largura / altura do mapa
const PROPORCAO_MAPA = 1.6

export function Resultado() {
  const { fase, erroAcao, abrirPasta, analisar, continuar, escolherPasta, voltarAoInicio, mostrarNoExplorador } =
    useExplorar()
  const [modo, setModo] = useState<Modo>('dividido')
  const [selecionado, setSelecionado] = useState<number | null>(null)
  if (fase.tipo !== 'resultado') return null

  const { nivel, fim, caminho, percentual } = fase
  const cancelada = fim.estado === 'cancelada'
  const vazia = nivel.entradas.length === 0
  const nomeDoPai = nivel.trilha.length > 1 ? nivel.trilha[nivel.trilha.length - 2]?.nome : undefined

  const subtitulo = cancelada
    ? `Varredura cancelada${percentual === null ? '' : ` em ${Math.round(percentual)}%`} · ${formatarCronometro(fim.segundos)} · resultado parcial`
    : `Varredura concluída em ${formatarDuracao(fim.segundos)} · ${formatarBytes(fim.bytes)} em ${formatarInteiro(fim.itens)} itens`

  return (
    <>
      <Cabecalho subtitulo={subtitulo}>
        {cancelada ? (
          <button type="button" className={styles.botao} onClick={() => void escolherPasta()}>
            Escolher outra pasta
          </button>
        ) : (
          <>
            <button type="button" className={styles.botao} onClick={voltarAoInicio}>
              <FolderSearch size={15} strokeWidth={1.5} aria-hidden="true" />
              Nova varredura
            </button>
            <button type="button" className={styles.botao} onClick={() => void mostrarNoExplorador(nivel.id)}>
              <ExternalLink size={15} strokeWidth={1.5} aria-hidden="true" />
              Mostrar no Explorador
            </button>
          </>
        )}
      </Cabecalho>
      <Recusa texto={erroAcao} />

      <div className={styles.barraFerramentas}>
        <button
          type="button"
          className={`${styles.botao} ${styles.subir}`}
          aria-label="Subir um nível"
          disabled={nivel.pai === null}
          onClick={() => nivel.pai !== null && void abrirPasta(nivel.pai)}
        >
          <ArrowUp size={16} strokeWidth={1.5} aria-hidden="true" />
        </button>
        <nav className={styles.trilha} aria-label="Caminho">
          <ol>
            {nivel.trilha.map((degrau, i) => {
              const atual = i === nivel.trilha.length - 1
              const conteudo = (
                <>
                  {i === 0 && <HardDrive size={14} strokeWidth={1.5} aria-hidden="true" />}
                  {degrau.nome}
                </>
              )
              return (
                <li key={`${i}-${degrau.id}`} style={{ display: 'contents' }}>
                  {i > 0 && (
                    <span className={styles.separador} aria-hidden="true">
                      <ChevronRight size={14} strokeWidth={1.5} />
                    </span>
                  )}
                  {atual || degrau.id === null ? (
                    <span className={atual ? styles.degrauAtual : styles.degrau} aria-current={atual ? 'page' : undefined}>
                      {conteudo}
                    </span>
                  ) : (
                    <button type="button" className={styles.degrau} onClick={() => void abrirPasta(degrau.id as number)}>
                      {conteudo}
                    </button>
                  )}
                </li>
              )
            })}
          </ol>
        </nav>
        <div className={styles.abas} role="tablist" aria-label="Modo de exibição">
          {MODOS.map(({ id, rotulo, Icone }) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={modo === id}
              className={`${styles.aba} ${modo === id ? styles.abaAtiva : ''}`}
              onClick={() => setModo(id)}
            >
              <Icone size={14} strokeWidth={1.5} aria-hidden="true" />
              {rotulo}
            </button>
          ))}
        </div>
      </div>

      {cancelada && (
        <div className={styles.avisoAtencao} style={{ marginBottom: 12 }}>
          <TriangleAlert size={16} strokeWidth={1.5} aria-hidden="true" style={{ color: 'var(--warn)' }} />
          <div style={{ flex: 1 }}>
            <b>Varredura cancelada: os tamanhos abaixo são parciais.</b>
            <div className={styles.muted}>
              Pastas marcadas com ≥ podem ter mais conteúdo ainda não lido. As demais não foram analisadas.
            </div>
          </div>
          <button type="button" className={styles.botao} onClick={() => void analisar(caminho)}>
            <RotateCcw size={15} strokeWidth={1.5} aria-hidden="true" />
            Recomeçar
          </button>
          {fim.pode_continuar && (
            <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={() => void continuar()}>
              <Play size={15} strokeWidth={1.5} aria-hidden="true" />
              Continuar varredura
            </button>
          )}
        </div>
      )}

      {vazia ? (
        <div className={styles.vazio}>
          <div className={styles.circuloGrande}>
            <FolderSearch size={26} strokeWidth={1.5} aria-hidden="true" />
          </div>
          <h2 className={styles.h2}>Esta pasta está vazia</h2>
          <p className={styles.muted}>
            Nenhum arquivo ou subpasta em <span className={styles.mono}>{nivel.nome}</span>: 0 itens, 0 B. Escolha outra
            pasta ou volte um nível para ver o que ocupa espaço.
          </p>
          <div className={styles.vazioAcoes}>
            <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={() => void escolherPasta()}>
              Escolher outra pasta
            </button>
            {nivel.pai !== null && (
              <button type="button" className={styles.botao} onClick={() => void abrirPasta(nivel.pai as number)}>
                Voltar para {nomeDoPai ?? 'a pasta anterior'}
              </button>
            )}
          </div>
        </div>
      ) : (
        <div className={`${styles.corpo} ${modo === 'dividido' ? styles.corpoDividido : styles.corpoUnico}`}>
          {modo !== 'mapa' && (
            <div className={styles.cartaoLista}>
              <ListaPastas
                entradas={nivel.entradas}
                selecionado={selecionado}
                aoSelecionar={setSelecionado}
                aoAbrir={(id) => void abrirPasta(id)}
              />
            </div>
          )}
          {modo !== 'lista' && (
            <div className={styles.cartaoMapa}>
              <div className={styles.mapaTopo}>
                <span className={styles.eyebrow}>Mapa de tamanhos{cancelada ? ' (parcial)' : ''}</span>
                <span className={styles.muted}>{cancelada ? 'hachurado = não lido' : 'área = tamanho'}</span>
              </div>
              <MapaPastas
                entradas={nivel.entradas}
                proporcao={PROPORCAO_MAPA}
                selecionado={selecionado}
                aoSelecionar={setSelecionado}
                aoAbrir={(id) => void abrirPasta(id)}
              />
            </div>
          )}
        </div>
      )}
    </>
  )
}
