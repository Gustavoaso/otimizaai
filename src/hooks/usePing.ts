import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { resultadoPingValido, type ResumoPing } from './redeAtiva'

export type FasePing =
  | { tipo: 'repouso' }
  | { tipo: 'rodando' }
  | { tipo: 'resultado'; resumo: ResumoPing }
  | { tipo: 'erro'; motivo: string }

/**
 * Ping sob consentimento (RN08, RN08a). Nada é guardado: o diálogo abre a cada pedido e só o
 * `confirmar` (botão Continuar) chama o Rust, passando o aval. Sair da tela cancela o teste.
 */
export function usePing() {
  const [fase, setFase] = useState<FasePing>({ tipo: 'repouso' })
  const [dialogoAberto, setDialogoAberto] = useState(false)
  // Cada teste tem um número; resposta de um teste cancelado é ignorada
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
    invoke<unknown>('testar_ping', { consentimento: true }).then(
      valor => {
        if (minha !== rodada.current) return
        if (!resultadoPingValido(valor)) {
          setFase({ tipo: 'erro', motivo: 'A resposta do teste veio num formato inesperado.' })
        } else if (valor.estado === 'concluido') {
          setFase({ tipo: 'resultado', resumo: valor.resumo })
        } else if (valor.estado === 'sem_resposta') {
          setFase({
            tipo: 'erro',
            motivo: `Nenhuma das ${valor.resumo.amostras} tentativas obteve resposta. Pode ser falta de internet, ou uma VPN, proxy ou firewall bloqueando a conexão.`,
          })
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
    invoke('cancelar_ping').catch(() => {})
  }, [])

  // Sem teste em segundo plano: sair da tela interrompe o que estiver rodando
  useEffect(
    () => () => {
      if (rodando.current) {
        rodada.current++
        invoke('cancelar_ping').catch(() => {})
      }
    },
    [],
  )

  return { fase, dialogoAberto, pedir, recusar, confirmar, cancelar }
}
