import { AlertTriangle, CheckCircle2, Undo2 } from 'lucide-react'
import { formatarItens, formatarMb, type ResultadoDesfazer, type ResultadoLimpeza } from '../../hooks/limpeza'
import styles from './Limpeza.module.css'

function Numero({ rotulo, valor, nota, destaque }: { rotulo: string; valor: string; nota?: string | undefined; destaque?: boolean }) {
  return (
    <div className={destaque ? `${styles.numero} ${styles.numeroDestaque}` : styles.numero}>
      <span className={styles.eyebrow}>{rotulo}</span>
      <span className={styles.numeroValor}>{valor}</span>
      {nota && <span className={styles.muted}>{nota}</span>}
    </div>
  )
}

/** Resumo honesto (RN23b.6): movidos, pulados com motivo e o Desfazer, quando existe */
export function ResultadoMover({
  modo,
  resultado,
  erro,
  onDesfazer,
  onConcluir,
}: {
  modo: 'mover' | 'apagar'
  resultado: ResultadoLimpeza
  erro: string | null
  onDesfazer: () => void
  onConcluir: () => void
}) {
  const pulados = resultado.pulados
  return (
    <div className={styles.rolagem}>
      {erro && (
        <div role="alert" className={styles.avisoCritico} style={{ marginBottom: 12 }}>
          <AlertTriangle size={16} aria-hidden="true" style={{ color: 'var(--crit)' }} />
          <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>{erro}</span>
        </div>
      )}
      <div className={styles.card}>
        <div className={styles.registroTopo} style={{ padding: 0 }}>
          <span className={`${styles.chip} ${styles.chipOk}`}>
            <CheckCircle2 size={12} className={styles.checkFeito} aria-hidden="true" />
            Concluída
          </span>
          <h2 className={styles.modalTitulo} style={{ flex: 1 }}>
            {resultado.resumo}
          </h2>
        </div>
        <p className={styles.muted} style={{ marginTop: 6 }}>
          {modo === 'mover'
            ? 'O espaço só volta quando você esvaziar a lixeira.'
            : 'Apagados de vez. Não existe Desfazer para este passo.'}
        </p>
        <div className={styles.numeros}>
          <Numero rotulo={modo === 'mover' ? 'Movidos' : 'Apagados'} valor={formatarItens(resultado.quantidade)} nota={formatarMb(resultado.bytes)} destaque />
          <Numero rotulo="Pulados" valor={formatarItens(pulados.length)} nota={pulados.length > 0 ? 'Nada foi alterado neles' : undefined} />
          <Numero
            rotulo="Desfazer"
            valor={modo === 'mover' ? 'Disponível' : 'Indisponível'}
            nota={modo === 'mover' ? 'Registro guardado por 30 dias' : 'Apagado de vez'}
          />
        </div>
        <div className={styles.acoes} style={{ marginTop: 16 }}>
          {modo === 'mover' && (
            <button type="button" className={styles.botao} onClick={onDesfazer}>
              <Undo2 size={14} aria-hidden="true" />
              Desfazer limpeza
            </button>
          )}
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={onConcluir}>
            Concluir
          </button>
        </div>
      </div>

      {pulados.length > 0 && (
        <>
          <div className={styles.secao}>Pulados e o motivo</div>
          <div className={styles.lista}>
            {pulados.map(p => (
              <div key={p.id} className={styles.linhaItem} style={{ paddingLeft: 16 }}>
                <span className={styles.caminho} title={p.caminho}>
                  {p.caminho}
                </span>
                <span className={styles.muted}>{p.motivo}</span>
                <span className={`${styles.chip} ${styles.chipAviso}`}>
                  <AlertTriangle size={12} aria-hidden="true" />
                  Pulado
                </span>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  )
}

export function ResultadoDesfeito({ resultado, onConcluir }: { resultado: ResultadoDesfazer; onConcluir: () => void }) {
  return (
    <div className={styles.rolagem}>
      <div className={styles.card}>
        <div className={styles.registroTopo} style={{ padding: 0 }}>
          <span className={`${styles.chip} ${styles.chipInfo}`}>
            <Undo2 size={12} aria-hidden="true" />
            Desfeita
          </span>
          <h2 className={styles.modalTitulo} style={{ flex: 1 }}>
            {resultado.resumo}
          </h2>
        </div>
        <div className={styles.numeros}>
          <Numero rotulo="Restaurados" valor={formatarItens(resultado.restaurados)} nota={formatarMb(resultado.bytes)} />
          <Numero rotulo="Continuam na lixeira" valor={formatarItens(resultado.avisos.length)} nota="Já existe algo no caminho original" />
          <Numero rotulo="Indisponíveis" valor={formatarItens(resultado.indisponiveis)} nota="Você já tirou da lixeira" />
        </div>
        <div className={styles.acoes} style={{ marginTop: 16 }}>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={onConcluir}>
            Concluir
          </button>
        </div>
      </div>

      {resultado.avisos.length > 0 && (
        <>
          <div className={styles.secao}>Não restaurados e o motivo</div>
          <div className={styles.lista}>
            {resultado.avisos.map(a => (
              <div key={a.caminho} className={styles.linhaItem} style={{ paddingLeft: 16 }}>
                <span className={styles.caminho} title={a.caminho}>
                  {a.caminho}
                </span>
                <span className={styles.muted}>{a.motivo}</span>
                <span className={`${styles.chip} ${styles.chipAviso}`}>
                  <AlertTriangle size={12} aria-hidden="true" />
                  Pulado · já existe
                </span>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  )
}
