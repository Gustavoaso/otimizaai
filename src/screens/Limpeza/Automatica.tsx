import { useState } from 'react'
import { AlertTriangle, BellRing, CheckCircle2 } from 'lucide-react'
import {
  LIMITE_MAXIMO_MB,
  LIMITE_MINIMO_MB,
  formatarMb,
  lerLimiteMb,
  type ConfigAutomatica,
} from '../../hooks/limpeza'
import { useConfigAvisoLimpeza } from '../../hooks/useAvisoLimpeza'
import styles from './Limpeza.module.css'

function Formulario({
  inicial,
  erroSalvar,
  onSalvar,
}: {
  inicial: ConfigAutomatica
  erroSalvar: string | null
  onSalvar: (c: ConfigAutomatica) => Promise<boolean>
}) {
  const [ativa, setAtiva] = useState(inicial.ativa)
  const [limiteTexto, setLimiteTexto] = useState(String(inicial.limite_mb))
  const [salvo, setSalvo] = useState(false)

  const limite = lerLimiteMb(limiteTexto)
  const alterado = ativa !== inicial.ativa || limite !== inicial.limite_mb

  const salvar = async () => {
    if (limite === null) return
    setSalvo(false)
    setSalvo(await onSalvar({ ativa, modo: 'so_aviso', limite_mb: limite }))
  }

  return (
    <div className={styles.rolagem}>
      <p className={styles.muted} style={{ marginBottom: 12 }}>
        Um aviso por semana quando houver bastante para limpar. O app nunca apaga sozinho.
      </p>

      <div className={styles.card}>
        <div className={styles.opcao}>
          <span className={styles.tile} aria-hidden="true">
            <BellRing size={16} strokeWidth={1.5} />
          </span>
          <div className={styles.textoLinha}>
            <h2 className={styles.h2} id="rotulo-aviso-semanal">Aviso semanal</h2>
            {/* PREMISSA: semanal, aos sábados às 10:00, com o app aberto (RN23b.9). Confirmar com: dono */}
            <div className={styles.muted}>Aos sábados, às 10:00 (horário local), com o app aberto.</div>
          </div>
          <span className={`${styles.chip} ${ativa ? styles.chipOk : styles.chipNeutro}`}>
            {ativa ? 'Ligado' : 'Desligado'}
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={ativa}
            aria-labelledby="rotulo-aviso-semanal"
            className={`${styles.interruptor} ${ativa ? styles.interruptorLigado : ''}`}
            onClick={() => setAtiva(a => !a)}
          >
            <i />
          </button>
        </div>
      </div>

      <div className={styles.secao}>Modo</div>
      <div className={styles.card}>
        <div className={styles.opcao}>
          <div className={styles.textoLinha}>
            <h2 className={styles.h2}>Só aviso</h2>
            <div className={styles.muted}>
              O app soma só os itens de confiança alta e avisa quando passar do limite. Não monta lista e não apaga.
            </div>
          </div>
          <span className={`${styles.chip} ${styles.chipInfo}`}>Único modo</span>
        </div>
        <div className={styles.opcao} style={{ marginTop: 14 }}>
          <label htmlFor="limite-aviso" className={styles.h2}>Avisar acima de (MB)</label>
          <input
            id="limite-aviso"
            className={styles.campo}
            inputMode="numeric"
            value={limiteTexto}
            aria-invalid={limite === null}
            aria-describedby="ajuda-limite"
            onChange={e => {
              setLimiteTexto(e.target.value)
              setSalvo(false)
            }}
          />
          <span id="ajuda-limite" className={styles.muted} style={limite === null ? { color: 'var(--crit)' } : undefined}>
            {limite === null
              ? `Use um número inteiro de ${formatarMb(LIMITE_MINIMO_MB * 1_000_000)} a ${formatarMb(LIMITE_MAXIMO_MB * 1_000_000)}.`
              : `Avisa quando passar de ${formatarMb(limite * 1_000_000)}.`}
          </span>
        </div>
      </div>

      <div className={styles.secao}>Como funciona</div>
      <ol className={styles.passos}>
        {[
          'Analisa só leitura, uma vez por semana.',
          'Soma só os itens de confiança alta.',
          'Se passar do limite, mostra uma notificação com o total em MB.',
          'Nada é movido até você abrir a Limpeza e confirmar. Dá para desfazer.',
        ].map((texto, i) => (
          <li key={texto}>
            <span className={styles.passoNumero}>{i + 1}</span>
            <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>{texto}</span>
          </li>
        ))}
      </ol>

      {erroSalvar && (
        <div role="alert" className={styles.avisoCritico} style={{ marginTop: 16 }}>
          <AlertTriangle size={16} aria-hidden="true" style={{ color: 'var(--crit)' }} />
          <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>{erroSalvar}</span>
        </div>
      )}

      <div className={styles.acoes} style={{ marginTop: 16 }}>
        <button type="button" className={`${styles.botao} ${styles.primario}`} disabled={limite === null || !alterado} onClick={salvar}>
          Salvar
        </button>
        {salvo && !alterado && (
          <span role="status" className={`${styles.chip} ${styles.chipOk}`}>
            <CheckCircle2 size={12} aria-hidden="true" />
            Configuração guardada
          </span>
        )}
      </div>
    </div>
  )
}

export function Automatica() {
  const { config, estado, erroSalvar, salvar } = useConfigAvisoLimpeza()

  if (estado === 'carregando') {
    return (
      <div className={styles.centro} role="status">
        <h2 className={styles.h2}>Carregando a configuração…</h2>
      </div>
    )
  }
  if (estado === 'erro') {
    return (
      <div className={styles.rolagem}>
        <div role="alert" className={styles.avisoCritico}>
          <AlertTriangle size={16} aria-hidden="true" style={{ color: 'var(--crit)' }} />
          <span className={styles.muted} style={{ color: 'var(--text-primary)' }}>
            Não foi possível ler a configuração do aviso. Feche e abra a tela para tentar de novo.
          </span>
        </div>
      </div>
    )
  }
  return <Formulario inicial={config} erroSalvar={erroSalvar} onSalvar={salvar} />
}
