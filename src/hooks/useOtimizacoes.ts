import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import {
  mensagemDe,
  mudancasPendentes,
  type ItemAjuste,
  type ItemPerfil,
  type ListaInicializacao,
  type LoteOtimizacao,
  type Perfil,
  type ResultadoAjuste,
  type ResultadoDesfazer,
  type ResultadoInicializacao,
  type ResultadoPerfil,
} from './otimizacoes'

export type Carga<T> = { tipo: 'carregando' } | { tipo: 'erro'; mensagem: string } | { tipo: 'pronto'; dados: T }

/** O que a última ação fez; fica à vista (com Desfazer) até o usuário dispensar */
export type Resposta =
  | { tipo: 'ajuste'; titulo: string; resultado: ResultadoAjuste }
  | { tipo: 'perfil'; titulo: string; resultado: ResultadoPerfil }
  | { tipo: 'inicializacao'; resultado: ResultadoInicializacao }
  | { tipo: 'desfeito'; resultado: ResultadoDesfazer }

interface Ajustes {
  ajustes: ItemAjuste[]
  perfis: Perfil[]
}

/**
 * Estado da tela Otimizações: ajustes, perfis e apps de inicialização. Nada muda no sistema sem o
 * chamador ter pedido (a confirmação é da tela). Uma ação por vez, como no backend.
 */
export function useOtimizacoes() {
  const [ajustes, setAjustes] = useState<Carga<Ajustes>>({ tipo: 'carregando' })
  const [inicializacao, setInicializacao] = useState<Carga<ListaInicializacao>>({ tipo: 'carregando' })
  const [marcas, setMarcas] = useState<ReadonlyMap<string, boolean>>(new Map())
  const [resposta, setResposta] = useState<Resposta | null>(null)
  const [erroAcao, setErroAcao] = useState<string | null>(null)
  const [ocupado, setOcupado] = useState<string | null>(null)
  // Muda quando algo foi alterado: o histórico recarrega
  const [versao, setVersao] = useState(0)
  const ocupadaRef = useRef(false)

  const lerAjustes = useCallback(
    () =>
      Promise.all([invoke<ItemAjuste[]>('get_ajustes'), invoke<Perfil[]>('get_perfis')]).then(
        ([lista, perfis]): Carga<Ajustes> => ({ tipo: 'pronto', dados: { ajustes: lista, perfis } }),
        (erro): Carga<Ajustes> => ({ tipo: 'erro', mensagem: mensagemDe(erro) }),
      ),
    [],
  )

  const lerInicializacao = useCallback(
    () =>
      invoke<ListaInicializacao>('get_inicializacao').then(
        (dados): Carga<ListaInicializacao> => ({ tipo: 'pronto', dados }),
        (erro): Carga<ListaInicializacao> => ({ tipo: 'erro', mensagem: mensagemDe(erro) }),
      ),
    [],
  )

  // Leitura inicial ao abrir a tela. O estado inicial já é "carregando": sem setState síncrono
  useEffect(() => {
    let ativo = true
    void lerAjustes().then(c => ativo && setAjustes(c))
    void lerInicializacao().then(c => ativo && setInicializacao(c))
    return () => {
      ativo = false
    }
  }, [lerAjustes, lerInicializacao])

  const recarregar = useCallback(async () => {
    setAjustes({ tipo: 'carregando' })
    setInicializacao({ tipo: 'carregando' })
    setMarcas(new Map())
    await Promise.all([lerAjustes().then(setAjustes), lerInicializacao().then(setInicializacao)])
  }, [lerAjustes, lerInicializacao])

  // Roda uma ação que muda o sistema. Segunda ação com uma em curso é ignorada (o backend recusaria)
  const executar = useCallback(
    async (descricao: string, ao: () => Promise<Resposta>) => {
      if (ocupadaRef.current) return
      ocupadaRef.current = true
      setOcupado(descricao)
      setErroAcao(null)
      try {
        setResposta(await ao())
      } catch (erro) {
        setResposta(null)
        setErroAcao(mensagemDe(erro))
      } finally {
        // Mesmo com erro o sistema pode ter mudado: relê o estado e recarrega o histórico
        ocupadaRef.current = false
        setOcupado(null)
        setVersao(v => v + 1)
        setMarcas(new Map())
        void lerAjustes().then(setAjustes)
        void lerInicializacao().then(setInicializacao)
      }
    },
    [lerAjustes, lerInicializacao],
  )

  const aplicarAjuste = useCallback(
    (item: Pick<ItemAjuste, 'ajuste' | 'titulo'>) =>
      executar(`Aplicando: ${item.titulo}`, async () => ({
        tipo: 'ajuste',
        titulo: item.titulo,
        resultado: await invoke<ResultadoAjuste>('aplicar_ajuste', { ajuste: item.ajuste }),
      })),
    [executar],
  )

  const aplicarPerfil = useCallback(
    (perfil: Pick<Perfil, 'id' | 'titulo'>, itens: ItemPerfil[], apps: string[]) =>
      executar(`Aplicando o perfil ${perfil.titulo}`, async () => ({
        tipo: 'perfil',
        titulo: perfil.titulo,
        resultado: await invoke<ResultadoPerfil>('aplicar_perfil', { perfil: perfil.id, itens, apps }),
      })),
    [executar],
  )

  const aplicarInicializacao = useCallback(
    (mudancas: { id: string; ligar: boolean }[]) =>
      executar('Aplicando a inicialização', async () => ({
        tipo: 'inicializacao',
        resultado: await invoke<ResultadoInicializacao>('aplicar_inicializacao', { mudancas }),
      })),
    [executar],
  )

  const desfazerRegistro = useCallback(
    (registroId: number) =>
      executar('Desfazendo', async () => ({
        tipo: 'desfeito',
        resultado: await invoke<ResultadoDesfazer>('desfazer_otimizacao', { registroId }),
      })),
    [executar],
  )

  const desfazerLote = useCallback(
    (loteId: number) =>
      executar('Desfazendo', async () => ({
        tipo: 'desfeito',
        resultado: await invoke<ResultadoDesfazer>('desfazer_lote_otimizacao', { loteId }),
      })),
    [executar],
  )

  const alternarApp = useCallback((id: string, ligar: boolean, ativoAgora: boolean) => {
    setMarcas(atual => {
      const novo = new Map(atual)
      if (ligar === ativoAgora) novo.delete(id)
      else novo.set(id, ligar)
      return novo
    })
  }, [])

  const mudancas = inicializacao.tipo === 'pronto' ? mudancasPendentes(inicializacao.dados.apps, marcas) : []

  return {
    ajustes,
    inicializacao,
    mudancas,
    marcas,
    resposta,
    erroAcao,
    ocupado,
    versao,
    recarregar,
    aplicarAjuste,
    aplicarPerfil,
    aplicarInicializacao,
    desfazerRegistro,
    desfazerLote,
    alternarApp,
    limparMarcas: () => setMarcas(new Map()),
    dispensar: () => {
      setResposta(null)
      setErroAcao(null)
    },
  }
}

/** Registro das otimizações dos últimos 30 dias (RN24a.7); recarrega quando `versao` muda */
export function useHistoricoOtimizacoes(versao: unknown) {
  const [estado, setEstado] = useState<Carga<LoteOtimizacao[]>>({ tipo: 'carregando' })

  useEffect(() => {
    let ativo = true
    invoke<LoteOtimizacao[]>('get_historico_otimizacoes').then(
      dados => ativo && setEstado({ tipo: 'pronto', dados }),
      erro => ativo && setEstado({ tipo: 'erro', mensagem: mensagemDe(erro) }),
    )
    return () => {
      ativo = false
    }
  }, [versao])

  return estado
}
