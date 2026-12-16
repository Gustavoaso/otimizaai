import { useEffect, useRef, type ReactNode } from 'react'
import { Nota, Secao } from '../../components/Detalhe/Detalhe'
import { DESTINO_PING, formatarMb, formatarMbps, formatarMs, formatarPerda, formatarSegundos } from '../../hooks/redeAtiva'
import type { useDownload } from '../../hooks/useDownload'
import type { usePing } from '../../hooks/usePing'
import styles from './DetalheRede.module.css'

type Ping = ReturnType<typeof usePing>
type Velocidade = ReturnType<typeof useDownload>

interface PropsDialogo {
  titulo: string
  onContinuar: () => void
  onCancelar: () => void
  children: ReactNode
}

function DialogoConsentimento({ titulo, onContinuar, onCancelar, children }: PropsDialogo) {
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
      <div ref={caixa} className={styles.modal} role="dialog" aria-modal="true" aria-labelledby="consentimento-titulo">
        <h2 id="consentimento-titulo" className={styles.modalTitulo}>
          {titulo}
        </h2>
        <p>
          Destino: <span className={styles.mono}>{DESTINO_PING}</span>
        </p>
        <p>Seu endereço IP chega a esse servidor.</p>
        {children}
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

export function TestePing({ ping, velocidade }: { ping: Ping; velocidade: Velocidade }) {
  const { fase, dialogoAberto, pedir, recusar, confirmar, cancelar } = ping
  const vel = velocidade.fase
  // Um teste por vez: com um rodando, os botões de iniciar saem e fica só o Cancelar dele
  const ocupado = fase.tipo === 'rodando' || vel.tipo === 'rodando'
  return (
    <Secao titulo="Testes ativos">
      {!ocupado && (
        <div className={styles.acoes}>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={pedir}>
            Testar ping
          </button>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={velocidade.pedir}>
            Testar velocidade
          </button>
          {fase.tipo === 'repouso' && vel.tipo === 'repouso' && <Nota>Nada é enviado até você confirmar.</Nota>}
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
      {vel.tipo === 'rodando' && (
        <div className={styles.acoes}>
          {/* PREMISSA: sem contagem ao vivo (o command devolve só o resultado final) */}
          <p role="status">Medindo download… (até 15 s ou 100 MB)</p>
          <button type="button" className={styles.botao} onClick={velocidade.cancelar}>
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
      {vel.tipo === 'resultado' && (
        <>
          <p className={styles.concluido}>Concluído</p>
          <dl className={styles.numeros}>
            <div>
              <dt>Download</dt>
              <dd>{`${vel.medido.acima_de ? 'acima de ' : ''}${formatarMbps(vel.medido.mbps)}`}</dd>
            </div>
          </dl>
          <Nota>
            Download medido em {formatarSegundos(vel.medido.segundos)} · usou {formatarMb(vel.medido.bytes)} · {DESTINO_PING}
            {vel.medido.acima_de && ' · a conexão é mais rápida que o teste consegue medir'}
          </Nota>
        </>
      )}
      {vel.tipo === 'indisponivel' && (
        <div className={styles.acoes}>
          <p role="alert">
            Teste de velocidade indisponível. O servidor da Cloudflare não respondeu ou limitou o teste agora. Verifique sua conexão e tente de novo mais
            tarde. Nada foi alterado no seu computador.
          </p>
          <button type="button" className={styles.botao} onClick={velocidade.pedir}>
            Tentar a velocidade de novo
          </button>
        </div>
      )}
      {vel.tipo === 'erro' && (
        <div className={styles.acoes}>
          <p role="alert">Não foi possível medir a velocidade. {vel.motivo}</p>
          <button type="button" className={styles.botao} onClick={velocidade.pedir}>
            Tentar a velocidade de novo
          </button>
        </div>
      )}
      {dialogoAberto && (
        <DialogoConsentimento titulo="Testar o ping?" onContinuar={confirmar} onCancelar={recusar}>
          {/* PREMISSA: 10 conexões TCP sem dados somam bem menos de 10 KB (RN08a); é estimativa */}
          <p>Gasta menos de 10 KB (estimativa). Faz 10 conexões TCP curtas para medir a latência.</p>
        </DialogoConsentimento>
      )}
      {velocidade.dialogoAberto && (
        <DialogoConsentimento titulo="Testar a velocidade?" onContinuar={velocidade.confirmar} onCancelar={velocidade.recusar}>
          <p>Gasta até 100 MB (estimativa). Baixa dados de teste por até 15 s e pode consumir sua franquia.</p>
        </DialogoConsentimento>
      )}
    </Secao>
  )
}
