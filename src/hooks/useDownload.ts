import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { resultadoDownloadValido, type ResultadoDownload } from './redeAtiva'

export type ResultadoMedido = Extract<ResultadoDownload, { estado: 'concluido' }>

export type FaseDownload =
  | { tipo: 'repouso' }
  | { tipo: 'rodando' }
  | { tipo: 'resultado'; medido: ResultadoMedido }
  | { tipo: 'indisponivel' }
  | { tipo: 'erro'; motivo: string }

/**
 * Speed test de download sob consentimento (RN08, RN08a, D-061). Mesmo desenho do `usePing`: o
 * diálogo abre a cada pedido, só o `confirmar` chama o Rust (com o aval) e sair da tela cancela.
 */
export function useDownload() {
  const [fase, setFase] = useState<FaseDownload>({ tipo: 'repouso' })
  const [dialogoAberto, setDialogoAberto] = useState(false)
  const rodada = useRef(0)
  const rodando = useRef(false)
  const estaRodando = fase.tipo === 'rodando'
  useEffect(() => {
    rodando.current = estaRodando
  }, [estaRodando])

  const pedir = useCallback(() => setDialogoAberto(true), [])
  const recusar = useCallback(() => setDialogoAberto(false), [])

  const confirmar = useCallback(() => {
    setDialogoAberto(false)
    const minha = ++rodada.current
    setFase({ tipo: 'rodando' })
    invoke<unknown>('testar_download', { consentimento: true }).then(
      valor => {
        if (minha !== rodada.current) return
        if (!resultadoDownloadValido(valor)) {
          setFase({ tipo: 'erro', motivo: 'A resposta do teste veio num formato inesperado.' })
        } else if (valor.estado === 'concluido') {
          setFase({ tipo: 'resultado', medido: valor })
        } else if (valor.estado === 'indisponivel') {
          setFase({ tipo: 'indisponivel' })
        } else {
          setFase({ tipo: 'repouso' })
        }
      },
      (e: unknown) => {
        if (minha !== rodada.current) return
        setFase({ tipo: 'erro', motivo: typeof e === 'string' ? e : 'O teste parou de forma inesperada.' })
      },
    )
  }, [])

  const cancelar = useCallback(() => {
    rodada.current++
    setFase({ tipo: 'repouso' })
    invoke('cancelar_download').catch(() => {})
  }, [])

  useEffect(
    () => () => {
      if (rodando.current) {
        rodada.current++
        invoke('cancelar_download').catch(() => {})
      }
    },
    [],
  )

  return { fase, dialogoAberto, pedir, recusar, confirmar, cancelar }
}
