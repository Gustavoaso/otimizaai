import { AlertTriangle, History, Undo2 } from 'lucide-react'
import type { Carga } from '../../hooks/useOtimizacoes'
import { formatarQuando, type LoteOtimizacao, type RegistroOtimizacao } from '../../hooks/otimizacoes'
import { tituloAlvoModoMinimo } from '../../hooks/modoMinimo'
import { Centro } from './Centro'
import { Chip } from './Chips'
import styles from './Otimizacoes.module.css'

const ORIGEM: Record<string, string> = { inicializacao: 'Apps de inicialização', modo_minimo: 'Modo mínimo' }

function nomeItem(i: RegistroOtimizacao, titulos: Record<string, string>): string {
  if (i.tipo === 'modo_minimo') return tituloAlvoModoMinimo(i.alvo)
  return titulos[i.alvo] ?? i.alvo
}

// Os perfis foram retirados (D-084), mas lotes antigos gravados como "perfil:<id>" continuam listados e desfazíveis
function nomeOrigem(origem: string): string {
  if (origem.startsWith('perfil:')) return `Lote antigo (perfil ${origem.slice(7)})`
  return ORIGEM[origem] ?? origem
}

interface Props {
  carga: Carga<LoteOtimizacao[]>
  titulos: Record<string, string>
  ocupado: boolean
  onDesfazerLote: (loteId: number) => void
  /** O Desfazer do Modo mínimo pede administrador e mora na aba dele (o backend recusa pelo histórico) */
  onAbrirModoMinimo: () => void
}

export function AbaHistorico({ carga, titulos, ocupado, onDesfazerLote, onAbrirModoMinimo }: Props) {
  if (carga.tipo === 'carregando') {
    return <Centro papel="status" icone={<History size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo o histórico…" />
  }
  if (carga.tipo === 'erro') {
    return <Centro papel="alert" icone={<AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Não consegui ler o histórico" texto={carga.mensagem} />
  }
  if (carga.dados.length === 0) {
    return <Centro icone={<History size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Nenhuma otimização nos últimos 30 dias" texto="O que você aplicar aparece aqui, com Desfazer." />
  }
  return (
    <div className={styles.rolagem}>
      <div className={`${styles.lista} mv-cascata`}>
        {carga.dados.map(l => (
          <div key={l.id} className={styles.registro}>
            <div className={styles.registroTopo}>
              <div className={styles.textoLinha}>
                <div className={styles.nomeProcesso}>{nomeOrigem(l.origem)}</div>
                <div className={styles.muted}>
                  {formatarQuando(l.criado_em)} · {l.itens.length} {l.itens.length === 1 ? 'alteração' : 'alterações'}
                  {l.apps_antes !== null && l.apps_depois !== null && ` · apps na inicialização: ${l.apps_antes} para ${l.apps_depois}`}
                </div>
              </div>
              {l.pode_desfazer && l.itens.some(i => i.tipo === 'modo_minimo') ? (
                <button type="button" className={styles.botao} onClick={onAbrirModoMinimo}>
                  <Undo2 size={14} aria-hidden="true" />
                  Desfazer no Modo mínimo
                </button>
              ) : l.pode_desfazer ? (
                <button type="button" className={styles.botao} disabled={ocupado} aria-label={`Desfazer o lote de ${formatarQuando(l.criado_em)}`} onClick={() => onDesfazerLote(l.id)}>
                  <Undo2 size={14} aria-hidden="true" />
                  Desfazer
                </button>
              ) : (
                <Chip tom="neutro">Nada a desfazer</Chip>
              )}
            </div>
            <ul className={styles.itensPainel} style={{ padding: '0 16px 12px' }}>
              {l.itens.map(i => (
                <li key={i.id}>
                  <Chip tom={i.estado === 'aplicado' ? 'ok' : i.estado === 'falhou' ? 'critico' : i.estado === 'pendente' ? 'aviso' : 'neutro'}>
                    {i.estado === 'aplicado' ? 'Aplicado' : i.estado === 'falhou' ? 'Falhou' : i.estado === 'pendente' ? 'Pendente' : 'Desfeito'}
                  </Chip>
                  {nomeItem(i, titulos)}
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </div>
  )
}
