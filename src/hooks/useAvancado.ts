import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { mensagemDe } from './otimizacoes'
import type { Carga } from './useOtimizacoes'
import type { AcaoAvancado, ItemAvancado, ListaAvancado, PlanoVisivel, ResultadoAcao } from './avancado'

/**
 * Estado da seção Avançado (RN24b). Lê só quando `ativo` vira verdadeiro (a primeira vez que a aba abre).
 * O fluxo é planejar, confirmar (só risco alto) e executar; a tela devolve ao backend apenas o id do plano.
 * Uma ação por vez, como no backend (trava única das otimizações).
 */
export function useAvancado(ativo: boolean) {
  const [carga, setCarga] = useState<Carga<ListaAvancado>>({ tipo: 'carregando' })
  // Plano de risco alto esperando o "sim" da caixa de confirmação
  const [plano, setPlano] = useState<PlanoVisivel | null>(null)
  // Item cujo pedido está em andamento (UAC aberto ou aplicando)
  const [esperando, setEsperando] = useState<ItemAvancado | null>(null)
  const [resultados, setResultados] = useState<Partial<Record<ItemAvancado, ResultadoAcao>>>({})
  const [erro, setErro] = useState<string | null>(null)
  const ocupadaRef = useRef(false)
  const iniciouRef = useRef(false)

  const ler = useCallback(
    () =>
      invoke<ListaAvancado>('get_avancado').then(
        (dados): Carga<ListaAvancado> => ({ tipo: 'pronto', dados }),
        (e): Carga<ListaAvancado> => ({ tipo: 'erro', mensagem: mensagemDe(e) }),
      ),
    [],
  )

  useEffect(() => {
    if (!ativo || iniciouRef.current) return
    iniciouRef.current = true
    void ler().then(setCarga)
  }, [ativo, ler])

  const recarregar = useCallback(async () => {
    setCarga({ tipo: 'carregando' })
    setCarga(await ler())
  }, [ler])

  const executarPlano = useCallback(
    async (id: string, item: ItemAvancado) => {
      setEsperando(item)
      try {
        const r = await invoke<ResultadoAcao>('executar_plano_avancado', { planoId: id })
        setResultados(atual => ({ ...atual, [item]: r }))
      } catch (e) {
        setErro(mensagemDe(e))
      } finally {
        // Mesmo com erro o registro pode ter mudado: relê o estado de verdade
        setEsperando(null)
        ocupadaRef.current = false
        void ler().then(setCarga)
      }
    },
    [ler],
  )

  const pedir = useCallback(
    async (item: ItemAvancado, acao: AcaoAvancado) => {
      if (ocupadaRef.current) return
      ocupadaRef.current = true
      setErro(null)
      setResultados(atual => ({ ...atual, [item]: undefined }))
      try {
        const p = await invoke<PlanoVisivel>('planejar_avancado', { item, acao })
        if (p.exige_confirmacao && !p.confirmado) {
          // Risco alto: a caixa decide; a trava é solta até lá
          setPlano(p)
          ocupadaRef.current = false
          return
        }
        await executarPlano(p.id, item)
      } catch (e) {
        setErro(mensagemDe(e))
        ocupadaRef.current = false
      }
    },
    [executarPlano],
  )

  const confirmar = useCallback(async () => {
    if (!plano || ocupadaRef.current) return
    ocupadaRef.current = true
    const { id, item } = plano
    setPlano(null)
    try {
      await invoke<PlanoVisivel>('confirmar_plano_avancado', { planoId: id })
      await executarPlano(id, item)
    } catch (e) {
      setErro(mensagemDe(e))
      ocupadaRef.current = false
    }
  }, [plano, executarPlano])

  return {
    carga,
    plano,
    esperando,
    resultados,
    erro,
    pedir,
    confirmar,
    cancelarPlano: () => setPlano(null),
    recarregar,
  }
}
