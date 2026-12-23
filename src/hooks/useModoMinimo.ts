import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { mensagemDe } from './otimizacoes'
import type { Carga } from './useOtimizacoes'
import type { AcaoAvancado } from './avancado'
import { itensParaPlanejar, marcadosDoPerfil, marcadosPorPadrao, type ItemMinimo, type ListaModoMinimo, type PerfilMinimo, type PlanoModoMinimo, type ResultadoModoMinimo } from './modoMinimo'

/**
 * Estado do Modo mínimo (RN24d). Lê só quando `ativo` vira verdadeiro (a primeira vez que a aba abre).
 * Aplicar e Desfazer seguem planejar, caixa de confirmação (sempre), confirmar e executar (UAC);
 * a tela devolve ao backend só os ids da lista fechada e, depois, o id do plano.
 */
export function useModoMinimo(ativo: boolean) {
  const [carga, setCarga] = useState<Carga<ListaModoMinimo>>({ tipo: 'carregando' })
  // `null` até a primeira leitura: aí entra o padrão (Seguro marcado)
  const [marcados, setMarcados] = useState<ItemMinimo[] | null>(null)
  const [juntar, setJuntar] = useState(false)
  const [plano, setPlano] = useState<PlanoModoMinimo | null>(null)
  // Ação em andamento (UAC aberto ou gravando)
  const [esperando, setEsperando] = useState<AcaoAvancado | null>(null)
  const [resultado, setResultado] = useState<ResultadoModoMinimo | null>(null)
  const [erro, setErro] = useState<string | null>(null)
  const ocupadaRef = useRef(false)
  const iniciouRef = useRef(false)

  const ler = useCallback(
    () =>
      invoke<ListaModoMinimo>('get_modo_minimo').then(
        (dados): Carga<ListaModoMinimo> => ({ tipo: 'pronto', dados }),
        (e): Carga<ListaModoMinimo> => ({ tipo: 'erro', mensagem: mensagemDe(e) }),
      ),
    [],
  )

  const aplicarCarga = useCallback((c: Carga<ListaModoMinimo>) => {
    setCarga(c)
    if (c.tipo === 'pronto') setMarcados(atual => atual ?? marcadosPorPadrao(c.dados))
  }, [])

  useEffect(() => {
    if (!ativo || iniciouRef.current) return
    iniciouRef.current = true
    void ler().then(aplicarCarga)
  }, [ativo, ler, aplicarCarga])

  const recarregar = useCallback(async () => {
    setCarga({ tipo: 'carregando' })
    aplicarCarga(await ler())
  }, [ler, aplicarCarga])

  const alternar = useCallback((item: ItemMinimo) => {
    setMarcados(atual => {
      const lista = atual ?? []
      return lista.includes(item) ? lista.filter(i => i !== item) : [...lista, item]
    })
  }, [])

  const usarPerfil = useCallback(
    (perfil: PerfilMinimo) => {
      if (carga.tipo === 'pronto') setMarcados(marcadosDoPerfil(carga.dados, perfil))
    },
    [carga],
  )

  /** Planeja e abre a caixa; a trava é solta até o "sim" */
  const planejar = useCallback(async (pedido: () => Promise<PlanoModoMinimo>) => {
    if (ocupadaRef.current) return
    ocupadaRef.current = true
    setErro(null)
    setResultado(null)
    try {
      setPlano(await pedido())
    } catch (e) {
      setErro(mensagemDe(e))
    } finally {
      ocupadaRef.current = false
    }
  }, [])

  const pedirAplicar = useCallback(() => {
    if (carga.tipo !== 'pronto') return
    const itens = itensParaPlanejar(carga.dados, marcados ?? [])
    void planejar(() => invoke<PlanoModoMinimo>('planejar_modo_minimo', { itens, juntarSvchost: juntar }))
  }, [carga, marcados, juntar, planejar])

  const pedirDesfazer = useCallback(() => {
    void planejar(() => invoke<PlanoModoMinimo>('planejar_desfazer_modo_minimo'))
  }, [planejar])

  const confirmar = useCallback(async () => {
    if (!plano || ocupadaRef.current) return
    ocupadaRef.current = true
    const { id, acao } = plano
    setPlano(null)
    setEsperando(acao)
    try {
      await invoke('confirmar_plano_modo_minimo', { planoId: id })
      setResultado(await invoke<ResultadoModoMinimo>('executar_plano_modo_minimo', { planoId: id }))
    } catch (e) {
      setErro(mensagemDe(e))
    } finally {
      // Mesmo com erro o registro pode ter mudado: relê o estado de verdade
      setEsperando(null)
      ocupadaRef.current = false
      void ler().then(aplicarCarga)
    }
  }, [plano, ler, aplicarCarga])

  return {
    carga,
    marcados: marcados ?? [],
    juntar,
    plano,
    esperando,
    resultado,
    erro,
    alternar,
    alternarJuntar: () => setJuntar(j => !j),
    usarPerfil,
    pedirAplicar,
    pedirDesfazer,
    confirmar,
    cancelarPlano: () => setPlano(null),
    recarregar,
  }
}
