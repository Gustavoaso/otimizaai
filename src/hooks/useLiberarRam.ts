import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import {
  mensagemDe,
  type DiagnosticoMemoria,
  type Fechamento,
  type FaseRam,
  type ListaRam,
  chaveGrupo,
  type ResultadoFechamento,
} from './otimizacoes'
import type { Carga } from './useOtimizacoes'

export type EstadoRam =
  | { tipo: 'carregando' }
  | { tipo: 'erro'; mensagem: string }
  | { tipo: 'lista'; lista: ListaRam }
  | { tipo: 'fechando'; lista: ListaRam; fase: FaseRam }
  | { tipo: 'resultado'; resultado: ResultadoFechamento }

/** Quanto em quanto tempo a tela pergunta em que ponto está o fechamento */
const INTERVALO_FASE_MS = 400

export type EstadoReabrir = 'reabrindo' | 'reaberto' | string

/**
 * Estado da tela Liberar RAM: lista (só leitura), marcação, fechamento com as fases (fechando,
 * esperando 3 s, medindo) e Reabrir. Nada vem marcado e nada fecha sem o chamador pedir.
 */
export function useLiberarRam() {
  const [estado, setEstado] = useState<EstadoRam>({ tipo: 'carregando' })
  const [marcados, setMarcados] = useState<ReadonlySet<string>>(new Set())
  const [erroAcao, setErroAcao] = useState<string | null>(null)
  const [reabertos, setReabertos] = useState<ReadonlyMap<number, EstadoReabrir>>(new Map())
  const [diagnostico, setDiagnostico] = useState<Carga<DiagnosticoMemoria> | null>(null)
  const [historico, setHistorico] = useState<Carga<Fechamento[]> | null>(null)
  const fechandoRef = useRef(false)

  const ler = useCallback(async () => {
    try {
      const lista = await invoke<ListaRam>('get_lista_ram')
      setMarcados(new Set())
      setEstado({ tipo: 'lista', lista })
    } catch (erro) {
      setEstado({ tipo: 'erro', mensagem: mensagemDe(erro) })
    }
  }, [])

  // Primeira leitura ao abrir. O estado inicial já é "carregando": sem setState síncrono
  useEffect(() => {
    void ler()
  }, [ler])

  const atualizar = useCallback(() => {
    setErroAcao(null)
    setEstado({ tipo: 'carregando' })
    return ler()
  }, [ler])

  const alternar = useCallback((chave: string) => {
    setMarcados(atual => {
      const novo = new Set(atual)
      if (!novo.delete(chave)) novo.add(chave)
      return novo
    })
  }, [])

  // Enquanto fecha, pergunta a fase ao backend (o command só responde no fim)
  const consultandoFase = estado.tipo === 'fechando'
  useEffect(() => {
    if (!consultandoFase) return
    let ativo = true
    const id = setInterval(() => {
      invoke<FaseRam>('get_fase_ram').then(
        fase => ativo && setEstado(e => (e.tipo === 'fechando' ? { ...e, fase } : e)),
        () => undefined,
      )
    }, INTERVALO_FASE_MS)
    return () => {
      ativo = false
      clearInterval(id)
    }
  }, [consultandoFase])

  const fechar = useCallback(async () => {
    if (fechandoRef.current || estado.tipo !== 'lista') return
    const lista = estado.lista
    const pids = lista.grupos.filter(g => g.protegido === null && marcados.has(chaveGrupo(g))).flatMap(g => g.pids)
    if (pids.length === 0) return
    fechandoRef.current = true
    setErroAcao(null)
    setEstado({ tipo: 'fechando', lista, fase: { fase: 'fechando', enviados: 0, total: pids.length } })
    try {
      setEstado({ tipo: 'resultado', resultado: await invoke<ResultadoFechamento>('fechar_programas', { pids }) })
      setHistorico(null)
    } catch (erro) {
      // Pode ter fechado algo antes do erro: a lista volta e o usuário atualiza para conferir
      setEstado({ tipo: 'lista', lista })
      setErroAcao(mensagemDe(erro))
    } finally {
      fechandoRef.current = false
    }
  }, [estado, marcados])

  const reabrir = useCallback(async (itemId: number) => {
    setReabertos(a => new Map(a).set(itemId, 'reabrindo'))
    try {
      await invoke('reabrir_programa', { itemId })
      setReabertos(a => new Map(a).set(itemId, 'reaberto'))
    } catch (erro) {
      setReabertos(a => new Map(a).set(itemId, mensagemDe(erro)))
    }
  }, [])

  const verDiagnostico = useCallback(async () => {
    setDiagnostico({ tipo: 'carregando' })
    try {
      setDiagnostico({ tipo: 'pronto', dados: await invoke<DiagnosticoMemoria>('get_diagnostico_memoria') })
    } catch (erro) {
      setDiagnostico({ tipo: 'erro', mensagem: mensagemDe(erro) })
    }
  }, [])

  const verHistorico = useCallback(async () => {
    setHistorico({ tipo: 'carregando' })
    try {
      setHistorico({ tipo: 'pronto', dados: await invoke<Fechamento[]>('get_historico_fechamentos') })
    } catch (erro) {
      setHistorico({ tipo: 'erro', mensagem: mensagemDe(erro) })
    }
  }, [])

  return {
    estado,
    marcados,
    erroAcao,
    reabertos,
    diagnostico,
    historico,
    atualizar,
    alternar,
    fechar,
    reabrir,
    verDiagnostico,
    verHistorico,
    fecharHistorico: () => setHistorico(null),
    concluir: atualizar,
  }
}
