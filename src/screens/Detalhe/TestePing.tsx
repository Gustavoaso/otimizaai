import { useEffect, useRef } from 'react'
import { Nota, Secao } from '../../components/Detalhe/Detalhe'
import { DESTINO_PING, formatarMs, formatarPerda } from '../../hooks/redeAtiva'
import type { usePing } from '../../hooks/usePing'
import styles from './DetalheRede.module.css'

type Ping = ReturnType<typeof usePing>

function DialogoConsentimento({ onContinuar, onCancelar }: { onContinuar: () => void; onCancelar: () => void }) {
  const caixa = useRef<HTMLDivElement>(null)
  const cancelar = useRef<HTMLButtonElement>(null)

  // PREMISSA: o foco começa em Cancelar (o caminho que não envia nada) e volta a quem abriu
  useEffect(() => {
    const quemAbriu = document.activeElement
    cancelar.current?.focus()
    return () => {
      if (quemAbriu instanceof HTMLElement && quemAbriu.isConnected) quemAbriu.focus()
    }
  }, [])

  // Esc cancela; Tab não sai da caixa
  useEffect(() => {
    const aoTeclar = (e: KeyboardEvent) => {
      if (e.key === 'Escape') return onCancelar()
      if (e.key !== 'Tab' || !caixa.current) return
      const botoes = caixa.current.querySelectorAll<HTMLElement>('button')
      const primeiro = botoes[0]
      const ultimo = botoes[botoes.length - 1]
      if (!primeiro || !ultimo) return
      if (e.shiftKey && document.activeElement === primeiro) {
        e.preventDefault()
        ultimo.focus()
      } else if (!e.shiftKey && document.activeElement === ultimo) {
        e.preventDefault()
        primeiro.focus()
      }
    }
    document.addEventListener('keydown', aoTeclar)
    return () => document.removeEventListener('keydown', aoTeclar)
  }, [onCancelar])

  return (
    <div className={styles.fundo}>
      <div ref={caixa} className={styles.modal} role="dialog" aria-modal="true" aria-labelledby="ping-consentimento-titulo">
        <h2 id="ping-consentimento-titulo" className={styles.modalTitulo}>
          Testar o ping?
        </h2>
        <p>
          Destino: <span className={styles.mono}>{DESTINO_PING}</span>
        </p>
        <p>Seu endereço IP chega a esse servidor.</p>
        {/* PREMISSA: 10 conexões TCP sem dados somam bem menos de 10 KB (RN08a); é estimativa */}
        <p>Gasta menos de 10 KB (estimativa). Faz 10 conexões TCP curtas para medir a latência.</p>
        <div className={styles.modalAcoes}>
          <button ref={cancelar} type="button" className={styles.botao} onClick={onCancelar}>
            Cancelar
          </button>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={onContinuar}>
            Continuar
          </button>
        </div>
      </div>
    </div>
  )
}

export function TestePing({ ping }: { ping: Ping }) {
  const { fase, dialogoAberto, pedir, recusar, confirmar, cancelar } = ping
  return (
    <Secao titulo="Testes ativos">
      {fase.tipo === 'repouso' && (
        <div className={styles.acoes}>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={pedir}>
            Testar ping
          </button>
          <Nota>Nada é enviado até você confirmar.</Nota>
        </div>
      )}
      {fase.tipo === 'rodando' && (
        <div className={styles.acoes}>
          <p role="status">Testando ping… (10 amostras)</p>
          <button type="button" className={styles.botao} onClick={cancelar}>
            Cancelar
          </button>
        </div>
      )}
      {fase.tipo === 'resultado' && (
        <>
          <p className={styles.concluido}>Concluído</p>
          <dl className={styles.numeros}>
            <div>
              <dt>Mediana</dt>
              <dd>{fase.resumo.mediana_ms === null ? '—' : formatarMs(fase.resumo.mediana_ms)}</dd>
            </div>
            <div>
              <dt>Jitter</dt>
              <dd>{fase.resumo.jitter_ms === null ? '—' : formatarMs(fase.resumo.jitter_ms)}</dd>
            </div>
            <div>
              <dt>Perda</dt>
              <dd>{formatarPerda(fase.resumo.perda_pct)}</dd>
            </div>
          </dl>
          <Nota>
            Latência TCP · {fase.resumo.amostras} amostras · {DESTINO_PING}
            {fase.resumo.respondidas < fase.resumo.amostras && ` · ${fase.resumo.respondidas} responderam`}
          </Nota>
          <div className={styles.acoes}>
            <button type="button" className={styles.botao} onClick={pedir}>
              Testar ping
            </button>
          </div>
        </>
      )}
      {fase.tipo === 'erro' && (
        <div className={styles.acoes}>
          <p role="alert">Não foi possível medir o ping. {fase.motivo}</p>
          <button type="button" className={styles.botao} onClick={pedir}>
            Tentar de novo
          </button>
        </div>
      )}
      {dialogoAberto && <DialogoConsentimento onContinuar={confirmar} onCancelar={recusar} />}
    </Secao>
  )
}
