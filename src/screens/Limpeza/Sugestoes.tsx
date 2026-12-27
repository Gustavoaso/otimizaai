import { useEffect, useRef, useState } from 'react'
import { AlertTriangle, ChevronDown, ChevronUp, Info, Trash2 } from 'lucide-react'
import {
  agruparPlano,
  formatarItens,
  formatarMb,
  podeMover,
  type Categoria,
  type GrupoCategoria,
  type ItemPlano,
  type Plano,
} from '../../hooks/limpeza'
import { Confirmacao } from './Confirmacao'
import styles from './Limpeza.module.css'

// Itens desenhados por vez ao abrir uma categoria: uma pasta de cache pode ter milhares
const PAGINA_ITENS = 100

interface Props {
  plano: Plano
  selecionados: ReadonlySet<number>
  erroAcao: string | null
  onAlternarItem: (id: number) => void
  onMarcarCategoria: (categoria: Categoria, marcar: boolean) => void
  onMover: () => void
  onApagarDeVez: (ids: number[]) => void
}

// Caixa da categoria: indeterminada quando só parte dos itens está marcada
function CaixaCategoria({ grupo, marcados, onMarcar }: { grupo: GrupoCategoria; marcados: number; onMarcar: (m: boolean) => void }) {
  const ref = useRef<HTMLInputElement>(null)
  const parcial = marcados > 0 && marcados < grupo.itens.length
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = parcial
  }, [parcial])
  return (
    <input
      ref={ref}
      type="checkbox"
      className={styles.caixa}
      aria-label={`Marcar ${grupo.titulo}`}
      checked={marcados === grupo.itens.length}
      onChange={e => onMarcar(e.target.checked)}
    />
  )
}

function LinhaItem({ item, marcado, onAlternar }: { item: ItemPlano; marcado: boolean; onAlternar: () => void }) {
  return (
    <div className={styles.linhaItem}>
      <input
        type="checkbox"
        className={styles.caixa}
        aria-label={`Marcar ${item.nome}`}
        checked={marcado}
        onChange={onAlternar}
      />
      <span className={styles.caminho} title={item.caminho}>
        {item.caminho}
      </span>
      <span className={styles.tamanho}>{formatarMb(item.bytes)}</span>
    </div>
  )
}

function LinhaCategoria({
  grupo,
  selecionados,
  aberta,
  onAbrir,
  onAlternarItem,
  onMarcarCategoria,
  onApagarDeVez,
}: {
  grupo: GrupoCategoria
  selecionados: ReadonlySet<number>
  aberta: boolean
  onAbrir: () => void
  onAlternarItem: (id: number) => void
  onMarcarCategoria: (marcar: boolean) => void
  onApagarDeVez: () => void
}) {
  const [limite, setLimite] = useState(PAGINA_ITENS)
  const lixeira = grupo.id === 'lixeira_sistema'
  const alta = grupo.confianca === 'alta'
  const marcados = grupo.itens.filter(i => selecionados.has(i.id)).length

  return (
    <div>
      <div className={`${styles.linha} ${marcados > 0 ? styles.linhaMarcada : ''}`}>
        {lixeira ? (
          <span className={styles.tile} aria-hidden="true">
            <Trash2 size={16} strokeWidth={1.5} />
          </span>
        ) : alta ? (
          <CaixaCategoria grupo={grupo} marcados={marcados} onMarcar={onMarcarCategoria} />
        ) : (
          <span className={styles.tile} aria-hidden="true" />
        )}
        <div className={styles.textoLinha}>
          <div className={styles.tituloLinha}>
            <h3 className={styles.h2}>{grupo.titulo}</h3>
            <span className={`${styles.chip} ${alta ? styles.chipOk : lixeira ? styles.chipCritico : styles.chipAviso}`}>
              {lixeira ? <AlertTriangle size={12} aria-hidden="true" /> : <Info size={12} aria-hidden="true" />}
              {lixeira ? 'Só apagar de vez' : alta ? 'Confiança alta' : 'Confiança média'}
            </span>
          </div>
          <div className={styles.muted}>{grupo.descricao}</div>
        </div>
        <div>
          <div className={styles.tamanho}>{formatarMb(grupo.bytes)}</div>
          <div className={styles.tamanhoSub}>{formatarItens(grupo.itens.length)}</div>
        </div>
        {lixeira ? (
          <button type="button" className={`${styles.botao} ${styles.pequeno} ${styles.perigo}`} onClick={onApagarDeVez}>
            <Trash2 size={13} aria-hidden="true" />
            Apagar de vez…
          </button>
        ) : (
          <button
            type="button"
            className={`${styles.botao} ${styles.pequeno}`}
            aria-expanded={aberta}
            aria-label={`${aberta ? 'Fechar' : alta ? 'Ver itens de' : 'Revisar'} ${grupo.titulo}`}
            onClick={onAbrir}
          >
            {aberta ? <ChevronUp size={13} aria-hidden="true" /> : <ChevronDown size={13} aria-hidden="true" />}
            {aberta ? 'Fechar' : alta ? 'Ver itens' : 'Revisar'}
          </button>
        )}
      </div>
      {aberta && !lixeira && (
        <div className={styles.itens}>
          {grupo.itens.slice(0, limite).map(item => (
            <LinhaItem key={item.id} item={item} marcado={selecionados.has(item.id)} onAlternar={() => onAlternarItem(item.id)} />
          ))}
          {limite < grupo.itens.length && (
            <div className={styles.linhaItem}>
              <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={() => setLimite(l => l + PAGINA_ITENS)}>
                Mostrar mais {Math.min(PAGINA_ITENS, grupo.itens.length - limite)} de {formatarItens(grupo.itens.length - limite)}
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  )
}

export function Sugestoes({ plano, selecionados, erroAcao, onAlternarItem, onMarcarCategoria, onMover, onApagarDeVez }: Props) {
  const [abertas, setAbertas] = useState<ReadonlySet<Categoria>>(new Set())
  const [confirmando, setConfirmando] = useState<'mover' | 'apagar' | null>(null)

  const grupos = agruparPlano(plano)
  const moviveis = grupos.filter(g => podeMover({ categoria: g.id }))
  const escolhidos = plano.itens.filter(i => selecionados.has(i.id))
  const bytesEscolhidos = escolhidos.reduce((s, i) => s + i.bytes, 0)
  const alta = moviveis.filter(g => g.confianca === 'alta')
  const media = moviveis.filter(g => g.confianca === 'media')
  const manuais = escolhidos.filter(i => !i.pre_marcado).length
  const lixeira = grupos.find(g => g.id === 'lixeira_sistema')
  const porcentoMarcado = plano.bytes_total > 0 ? Math.min(100, (bytesEscolhidos / plano.bytes_total) * 100) : 0

  const alternarAberta = (id: Categoria) =>
    setAbertas(atual => {
      const novo = new Set(atual)
      if (!novo.delete(id)) novo.add(id)
      return novo
    })

  const renderGrupo = (g: GrupoCategoria) => (
    <LinhaCategoria
      key={g.id}
      grupo={g}
      selecionados={selecionados}
      aberta={abertas.has(g.id)}
      onAbrir={() => alternarAberta(g.id)}
      onAlternarItem={onAlternarItem}
      onMarcarCategoria={marcar => onMarcarCategoria(g.id, marcar)}
      onApagarDeVez={() => setConfirmando('apagar')}
    />
  )

  const porCategoria = (lista: GrupoCategoria[]) =>
    lista
      .map(g => ({ g, n: g.itens.filter(i => selecionados.has(i.id)).length }))
      .filter(({ n }) => n > 0)

  return (
    <>
      <div className={styles.rolagem}>
        {erroAcao && (
          <div role="alert" className={styles.avisoCritico} style={{ marginBottom: 12 }}>
            <AlertTriangle size={16} aria-hidden="true" style={{ color: 'var(--crit)' }} />
            <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>{erroAcao}</span>
          </div>
        )}

        <div className={`${styles.card} ${styles.resumo}`}>
          <div>
            <div className={styles.eyebrow}>Selecionado</div>
            <div className={styles.numeroGrande}>{formatarMb(bytesEscolhidos)}</div>
          </div>
          <div>
            <div
              className={styles.medidor}
              role="img"
              aria-label={`${formatarMb(bytesEscolhidos)} marcados de ${formatarMb(plano.bytes_total)} encontrados`}
            >
              <i className={styles.medidorMarcado} style={{ width: `${porcentoMarcado}%` }} />
              <i className={styles.medidorRevisar} style={{ flex: 1 }} />
            </div>
            <div className={styles.legenda}>
              <span className={styles.muted}>Marcado</span>
              <span className={styles.muted}>Para revisar (hachurado)</span>
              <span className={`${styles.muted} ${styles.mono}`} style={{ marginLeft: 'auto' }}>
                {formatarMb(plano.bytes_total)} encontrados
              </span>
            </div>
            <div className={styles.muted} style={{ marginTop: 4 }}>
              {alta.length === 1 ? '1 categoria de confiança alta já vem marcada' : `${alta.length} categorias de confiança alta já vêm marcadas`}
              {manuais > 0 && ` · ${manuais === 1 ? '1 item marcado' : `${manuais} itens marcados`} por você`}
            </div>
          </div>
        </div>

        {alta.length > 0 && (
          <>
            <div className={styles.secao}>Recomendado · confiança alta</div>
            <div className={`${styles.lista} mv-cascata`}>{alta.map(renderGrupo)}</div>
          </>
        )}
        {(media.length > 0 || lixeira) && (
          <>
            <div className={styles.secao}>Revisar · confiança média</div>
            <div className={styles.muted} style={{ marginBottom: 10 }}>
              Nada aqui vem marcado. Abra cada categoria e escolha item a item.
            </div>
            <div className={styles.lista}>
              {media.map(renderGrupo)}
              {lixeira && renderGrupo(lixeira)}
            </div>
          </>
        )}
      </div>

      <div className={styles.barraAcao} role="region" aria-label="Ação da limpeza">
        <div>
          <span className={`${styles.mono} ${styles.h2}`}>{formatarMb(bytesEscolhidos)}</span>{' '}
          <span className={styles.muted}>selecionados · {formatarItens(escolhidos.length)}</span>
        </div>
        <span className={styles.muted}>Vão para a lixeira. O espaço só volta ao esvaziá-la.</span>
        <button type="button" className={`${styles.botao} ${styles.primario}`} disabled={escolhidos.length === 0} onClick={() => setConfirmando('mover')}>
          <Trash2 size={15} aria-hidden="true" />
          Mover para a lixeira
        </button>
      </div>

      {confirmando === 'mover' && (
        <Confirmacao
          titulo={`Mover ${formatarMb(bytesEscolhidos)} para a lixeira?`}
          rotuloConfirmar="Mover para a lixeira"
          onCancelar={() => setConfirmando(null)}
          onConfirmar={() => {
            setConfirmando(null)
            onMover()
          }}
        >
          <p className={styles.muted}>
            {formatarItens(escolhidos.length)}. Nada é apagado de vez: tudo vai para a lixeira do sistema e dá para desfazer.
          </p>
          <ul style={{ listStyle: 'none', padding: 0 }}>
            {porCategoria(moviveis).map(({ g, n }) => (
              <li key={g.id} className={styles.registroTopo} style={{ padding: '6px 0' }}>
                <span className={styles.h2} style={{ flex: 1 }}>{g.titulo}</span>
                <span className={styles.muted}>{formatarItens(n)}</span>
              </li>
            ))}
          </ul>
          <div className={styles.aviso}>
            <Info size={16} aria-hidden="true" style={{ color: 'var(--info)' }} />
            <span className={styles.muted}>
              Antes de mover, o app confere cada item de novo. O que estiver em uso, sem permissão ou diferente da lista é pulado e aparece
              no resumo. A lista fica gravada por 30 dias.
            </span>
          </div>
        </Confirmacao>
      )}

      {confirmando === 'apagar' && lixeira && (
        <Confirmacao
          titulo="Apagar de vez a lixeira do sistema?"
          rotuloConfirmar="Apagar de vez"
          destrutiva
          onCancelar={() => setConfirmando(null)}
          onConfirmar={() => {
            setConfirmando(null)
            onApagarDeVez(lixeira.itens.map(i => i.id))
          }}
        >
          <p>
            Esta ação apaga{' '}
            <b>
              {formatarItens(lixeira.itens.length)} · {formatarMb(lixeira.bytes)}
            </b>{' '}
            definitivamente.
          </p>
          <div className={styles.avisoCritico}>
            <AlertTriangle size={16} aria-hidden="true" style={{ color: 'var(--crit)' }} />
            <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>
              <b>Não dá para desfazer.</b> Não existe Desfazer limpeza para este passo. Itens de limpezas anteriores que ainda estão na
              lixeira também deixam de poder ser restaurados.
            </span>
          </div>
        </Confirmacao>
      )}
    </>
  )
}
