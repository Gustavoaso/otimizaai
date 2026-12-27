import { useState, type ReactNode } from 'react'
import { AlertTriangle, CheckCircle2, Clock, History, Trash2, Undo2, XCircle } from 'lucide-react'
import {
  formatarData,
  formatarItens,
  formatarMb,
  type EstadoItem,
  type RegistroLimpeza,
} from '../../hooks/limpeza'
import type { EstadoHistorico } from '../../hooks/useLimpeza'
import styles from './Limpeza.module.css'

type ChipEstilo = 'chipNeutro' | 'chipInfo' | 'chipAviso' | 'chipOk' | 'chipCritico'

const ESTADOS_ITEM: Record<EstadoItem, { texto: string; estilo: ChipEstilo; icone: ReactNode }> = {
  pendente: { texto: 'Pendente', estilo: 'chipNeutro', icone: <Clock size={12} aria-hidden="true" /> },
  na_lixeira: { texto: 'Na lixeira', estilo: 'chipInfo', icone: <Trash2 size={12} aria-hidden="true" /> },
  pulado: { texto: 'Pulado', estilo: 'chipAviso', icone: <AlertTriangle size={12} aria-hidden="true" /> },
  restaurado: { texto: 'Restaurado', estilo: 'chipOk', icone: <CheckCircle2 size={12} aria-hidden="true" /> },
  indisponivel: { texto: 'Indisponível', estilo: 'chipNeutro', icone: <XCircle size={12} aria-hidden="true" /> },
  apagado_de_vez: { texto: 'Apagado de vez', estilo: 'chipCritico', icone: <Trash2 size={12} aria-hidden="true" /> },
}

const ESTADOS_REGISTRO = {
  em_andamento: { texto: 'Em andamento', estilo: 'chipNeutro' },
  concluida: { texto: 'Concluída', estilo: 'chipOk' },
  desfeita: { texto: 'Desfeita', estilo: 'chipInfo' },
} as const

// Itens por registro desenhados de uma vez
const ITENS_VISIVEIS = 50

function Registro({ registro, onDesfazer }: { registro: RegistroLimpeza; onDesfazer: (id: number) => void }) {
  const [aberto, setAberto] = useState(false)
  const estado = ESTADOS_REGISTRO[registro.estado]
  const apagada = registro.tipo === 'apagar_de_vez'
  const contagem = (e: EstadoItem) => registro.itens.filter(i => i.estado === e).length
  const resumo = [
    `${formatarItens(registro.itens.length)}`,
    contagem('restaurado') > 0 ? `${contagem('restaurado')} restaurados` : null,
    contagem('indisponivel') > 0 ? `${contagem('indisponivel')} indisponíveis` : null,
    contagem('pulado') > 0 ? `${contagem('pulado')} pulados` : null,
  ]
    .filter(Boolean)
    .join(' · ')
  const bytes = registro.itens.filter(i => i.estado !== 'pulado').reduce((s, i) => s + i.bytes, 0)
  const quando = formatarData(registro.criada_em)

  return (
    <div className={styles.registro}>
      <div className={styles.registroTopo}>
        <div className={styles.textoLinha}>
          <div className={styles.tituloLinha}>
            <h3 className={styles.h2}>{quando}</h3>
            <span className={`${styles.chip} ${styles[estado.estilo]}`}>{estado.texto}</span>
            {apagada && <span className={`${styles.chip} ${styles.chipCritico}`}>Apagada de vez · sem Desfazer</span>}
            {registro.pode_desfazer && (
              <span className={`${styles.chip} ${styles.chipOk}`}>
                <Undo2 size={12} aria-hidden="true" />
                Desfazer disponível
              </span>
            )}
          </div>
          <div className={styles.muted}>{apagada ? `${resumo} · apagados de vez` : `${resumo} · movidos para a lixeira`}</div>
        </div>
        <div className={styles.tamanho}>{formatarMb(bytes)}</div>
        <button
          type="button"
          className={`${styles.botao} ${styles.pequeno}`}
          aria-expanded={aberto}
          aria-label={`${aberto ? 'Ocultar' : 'Ver'} itens da limpeza de ${quando}`}
          onClick={() => setAberto(a => !a)}
        >
          {aberto ? 'Ocultar itens' : 'Ver itens'}
        </button>
        {registro.pode_desfazer && (
          <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={() => onDesfazer(registro.id)}>
            <Undo2 size={13} aria-hidden="true" />
            Desfazer limpeza
          </button>
        )}
      </div>
      {aberto && (
        <div className={styles.itens}>
          {registro.itens.slice(0, ITENS_VISIVEIS).map(item => {
            const e = ESTADOS_ITEM[item.estado]
            return (
              <div key={item.id} className={styles.linhaItem} style={{ paddingLeft: 16 }}>
                <span className={styles.caminho} title={item.caminho}>
                  {item.caminho}
                </span>
                {item.motivo && <span className={styles.muted}>{item.motivo}</span>}
                <span className={`${styles.chip} ${styles[e.estilo]}`}>
                  {e.icone}
                  {e.texto}
                </span>
                <span className={styles.tamanho}>{formatarMb(item.bytes)}</span>
              </div>
            )
          })}
          {registro.itens.length > ITENS_VISIVEIS && (
            <div className={styles.linhaItem}>
              <span className={styles.muted}>
                Mostrando {ITENS_VISIVEIS} de {formatarItens(registro.itens.length)}.
              </span>
            </div>
          )}
        </div>
      )}
    </div>
  )
}

export function Historico({ estado, onDesfazer }: { estado: EstadoHistorico; onDesfazer: (id: number) => void }) {
  if (estado.tipo === 'carregando') {
    return (
      <div className={styles.centro} role="status">
        <h2 className={styles.h2}>Carregando o histórico…</h2>
      </div>
    )
  }
  if (estado.tipo === 'erro') {
    return (
      <div className={styles.rolagem}>
        <div role="alert" className={styles.avisoCritico}>
          <AlertTriangle size={16} aria-hidden="true" style={{ color: 'var(--crit)' }} />
          <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>{estado.mensagem}</span>
        </div>
      </div>
    )
  }
  if (estado.registros.length === 0) {
    return (
      <div className={styles.centro}>
        <span className={styles.circulo}>
          <History size={24} strokeWidth={1.5} aria-hidden="true" />
        </span>
        <h2 className={styles.h2}>Nenhuma limpeza nos últimos 30 dias</h2>
        <p className={styles.muted}>Quando você limpar, o registro de cada item aparece aqui.</p>
      </div>
    )
  }
  return (
    <div className={styles.rolagem}>
      <p className={styles.muted} style={{ marginBottom: 12 }}>
        Registro das limpezas dos últimos 30 dias, com o estado de cada item.
      </p>
      <div className={`${styles.lista} mv-cascata`}>
        {estado.registros.map(r => (
          <Registro key={r.id} registro={r} onDesfazer={onDesfazer} />
        ))}
      </div>
    </div>
  )
}
