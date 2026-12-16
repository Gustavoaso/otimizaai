import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { Avaliacao, JogoResumo, PlacaCatalogo, ResultadoBusca } from './jogos'

export type FaseAvaliacao =
  | { tipo: 'nenhum' }
  | { tipo: 'avaliando'; jogo: JogoResumo }
  | { tipo: 'resultado'; avaliacao: Avaliacao }
  | { tipo: 'erro'; jogo: JogoResumo; mensagem: string }

function mensagemDe(erro: unknown): string {
  return typeof erro === 'string' && erro ? erro : 'Não foi possível avaliar o jogo. Tente de novo.'
}

/**
 * Estado da tela "Vai rodar?": busca no catálogo local, avaliação do jogo escolhido e a placa
 * informada pelo usuário. Respostas que chegam fora de ordem são descartadas.
 */
export function useVaiRodar() {
  const [consulta, setConsultaTexto] = useState('')
  const [busca, setBusca] = useState<ResultadoBusca | null>(null)
  const [erroBusca, setErroBusca] = useState(false)
  const [fase, setFase] = useState<FaseAvaliacao>({ tipo: 'nenhum' })
  const [placaId, setPlacaId] = useState<string | null>(null)
  const [placas, setPlacas] = useState<PlacaCatalogo[] | null>(null)
  const [escolhendoPlaca, setEscolhendoPlaca] = useState(false)
  const [detectados, setDetectados] = useState<ReadonlySet<string>>(new Set())
  const pedidoBusca = useRef(0)
  const pedidoAvaliacao = useRef(0)

  useEffect(() => {
    const numero = ++pedidoBusca.current
    invoke<ResultadoBusca>('buscar_jogos', { consulta }).then(
      r => {
        if (numero !== pedidoBusca.current) return
        setBusca(r)
        setErroBusca(false)
      },
      () => numero === pedidoBusca.current && setErroBusca(true),
    )
  }, [consulta])

  // Jogos instalados neste PC (chip "Detectado neste PC"); sem resposta, a lista segue sem o chip
  useEffect(() => {
    let vivo = true
    invoke<string[]>('get_jogos_detectados').then(
      ids => vivo && Array.isArray(ids) && setDetectados(new Set(ids)),
      () => {},
    )
    return () => {
      vivo = false
    }
  }, [])

  const avaliar = useCallback(async (jogo: JogoResumo, placa: string | null) => {
    const numero = ++pedidoAvaliacao.current
    setFase({ tipo: 'avaliando', jogo })
    try {
      const avaliacao = await invoke<Avaliacao>('avaliar_jogo', { jogoId: jogo.id, placaId: placa })
      if (numero === pedidoAvaliacao.current) setFase({ tipo: 'resultado', avaliacao })
    } catch (erro) {
      if (numero === pedidoAvaliacao.current) setFase({ tipo: 'erro', jogo, mensagem: mensagemDe(erro) })
    }
  }, [])

  // Digitar volta à lista: o jogo e a placa escolhidos deixam de valer
  const setConsulta = useCallback((texto: string) => {
    pedidoAvaliacao.current++
    setConsultaTexto(texto)
    setFase({ tipo: 'nenhum' })
    setPlacaId(null)
  }, [])

  const escolherJogo = useCallback(
    (jogo: JogoResumo) => {
      setConsultaTexto(jogo.nome)
      setPlacaId(null)
      void avaliar(jogo, null)
    },
    [avaliar],
  )

  const jogoAtual = fase.tipo === 'nenhum' ? null : fase.tipo === 'resultado' ? fase.avaliacao.jogo : fase.jogo

  const tentarDeNovo = useCallback(() => {
    if (jogoAtual) void avaliar(jogoAtual, placaId)
  }, [avaliar, jogoAtual, placaId])

  const abrirEscolhaDePlaca = useCallback(async () => {
    setEscolhendoPlaca(true)
    if (placas) return
    try {
      setPlacas(await invoke<PlacaCatalogo[]>('listar_placas'))
    } catch {
      setPlacas([])
    }
  }, [placas])

  const informarPlaca = useCallback(
    (id: string | null) => {
      setEscolhendoPlaca(false)
      setPlacaId(id)
      if (jogoAtual) void avaliar(jogoAtual, id)
    },
    [avaliar, jogoAtual],
  )

  return {
    consulta,
    setConsulta,
    busca,
    detectados,
    erroBusca,
    fase,
    escolherJogo,
    tentarDeNovo,
    placas,
    escolhendoPlaca,
    abrirEscolhaDePlaca,
    fecharEscolhaDePlaca: () => setEscolhendoPlaca(false),
    informarPlaca,
  }
}
