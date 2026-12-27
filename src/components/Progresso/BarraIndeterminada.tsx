import { useEffect, useState } from 'react'
import estilos from './Progresso.module.css'

/** Classe do ícone `Loader` que gira (para no movimento reduzido) */
export const classeGirar = estilos.girar ?? ''

export function formatarTempo(segundos: number): string {
  const total = Math.max(0, Math.floor(segundos))
  const minutos = Math.floor(total / 60)
  const resto = total % 60
  return `${String(minutos).padStart(2, '0')}:${String(resto).padStart(2, '0')}`
}

function Tempo() {
  const [segundos, setSegundos] = useState(0)

  useEffect(() => {
    const inicio = Date.now()
    const id = setInterval(() => setSegundos(Math.floor((Date.now() - inicio) / 1000)), 250)
    return () => clearInterval(id)
  }, [])

  return (
    <>
      <div className={estilos.tempo}>
        Tempo <b role="timer" aria-label="Tempo decorrido">{formatarTempo(segundos)}</b>
      </div>
      <div className={estilos.avisoMovimento}>Movimento reduzido: a barra pulsa devagar, sem se mover; o tempo segue contando.</div>
    </>
  )
}

interface Props {
  /** Nome da barra para leitor de tela. Sem ele a barra é só decoração (o texto ao lado já diz que está trabalhando). */
  rotulo?: string
  /** Mostra o cronômetro e, com movimento reduzido, o aviso de barra parada */
  comTempo?: boolean
  /** Texto do estado para leitor de tela (aria-valuetext), ex.: "Sem estimativa" */
  textoValor?: string
  /** Dentro de uma linha (flex): ocupa o espaço livre, sem margem nem largura máxima */
  solta?: boolean
}

export function BarraIndeterminada({ rotulo, comTempo = false, textoValor, solta = false }: Props) {
  const classe = `${estilos.barra} ${solta ? estilos.solta : ''}`
  return (
    <>
      {rotulo ? (
        <div className={classe} role="progressbar" aria-label={rotulo} aria-valuetext={textoValor}>
          <i />
        </div>
      ) : (
        <div className={classe} aria-hidden="true">
          <i />
        </div>
      )}
      {comTempo && <Tempo />}
    </>
  )
}
