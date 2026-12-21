import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { progressoDownloadValido, resultadoDownloadValido, type ProgressoDownload, type ResultadoDownload } from './redeAtiva'

export type ResultadoMedido = Extract<ResultadoDownload, { estado: 'concluido' }>

export type FaseDownload =
  | { tipo: 'repouso' }
  | { tipo: 'rodando'; progresso: ProgressoDownload | null }
  | { tipo: 'resultado'; medido: ResultadoMedido }
  | { tipo: 'indisponivel' }
  | { tipo: 'erro'; motivo: string }

/**
 * Speed test de download sob consentimento (RN08, RN08a, D-061, D-077), com a velocidade de cada segundo ao vivo. Mesmo desenho do `usePing`: o
 * diálogo abre a cada pedido, só o `confirmar` chama o Rust (com o aval) e sair da tela cancela.
 */
export function useDownload() {
  const [fase, setFase] = useState<FaseDownload>({ tipo: 'repouso' })
  const [dialogoAberto, setDialogoAberto] = useState(false)
  const rodada = useRef(0)
  const desligarProgresso = useRef<() => void>(() => {})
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
    setFase({ tipo: 'rodando', progresso: null })
    // O evento é só para mostrar o andamento; se falhar, o resultado final vem do command
    desligarProgresso.current()
    let ativo = true
    const registro = listen<unknown>('download-progresso', ({ payload }) => {
      if (ativo && minha === rodada.current && progressoDownloadValido(payload)) setFase({ tipo: 'rodando', progresso: payload })
    }).catch(() => () => {})
    desligarProgresso.current = () => {
      ativo = false
      void registro.then(parar => parar())
    }
    invoke<unknown>('testar_download', { consentimento: true }).then(
      valor => {
        if (minha !== rodada.current) return
        desligarProgresso.current()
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
        desligarProgresso.current()
        setFase({ tipo: 'erro', motivo: typeof e === 'string' ? e : 'O teste parou de forma inesperada.' })
      },
    )
  }, [])

  const cancelar = useCallback(() => {
    rodada.current++
    desligarProgresso.current()
    setFase({ tipo: 'repouso' })
    invoke('cancelar_download').catch(() => {})
  }, [])

  useEffect(
    () => () => {
      desligarProgresso.current()
      if (rodando.current) {
        rodada.current++
        invoke('cancelar_download').catch(() => {})
      }
    },
    [],
  )

  return { fase, dialogoAberto, pedir, recusar, confirmar, cancelar }
}
