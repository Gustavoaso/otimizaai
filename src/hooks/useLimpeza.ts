import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import {
  marcadosIniciais,
  podeMover,
  progressoLimpezaValido,
  type ProgressoLimpeza,
  type Categoria,
  type Plano,
  type RegistroLimpeza,
  type ResultadoDesfazer,
  type ResultadoLimpeza,
} from './limpeza'

export type FaseLimpeza =
  | { tipo: 'analisando' }
  | { tipo: 'erro'; mensagem: string }
  | { tipo: 'sugestoes'; plano: Plano }
  | { tipo: 'executando'; plano: Plano | null }
  | { tipo: 'resultado'; modo: 'mover' | 'apagar'; resultado: ResultadoLimpeza }
  | { tipo: 'desfeito'; resultado: ResultadoDesfazer }

// O backend devolve o erro como texto; qualquer outra coisa vira a mensagem genérica
function mensagemDe(erro: unknown): string {
  return typeof erro === 'string' && erro ? erro : 'Não foi possível concluir. Tente de novo.'
}

/**
 * Estado da tela Limpeza: análise (só leitura), marcação, mover para a lixeira, apagar de vez e
 * Desfazer. Nada é apagado aqui sem o chamador ter pedido: a confirmação é da tela.
 */
export function useLimpeza() {
  const [fase, setFase] = useState<FaseLimpeza>({ tipo: 'analisando' })
  const [selecionados, setSelecionados] = useState<ReadonlySet<number>>(new Set())
  const [erroAcao, setErroAcao] = useState<string | null>(null)
  // Andamento da limpeza em curso; null enquanto o backend ainda não avisou (barra indeterminada)
  const [progresso, setProgresso] = useState<ProgressoLimpeza | null>(null)

  const aplicarPlano = useCallback((plano: Plano) => {
    setSelecionados(marcadosIniciais(plano))
    setFase({ tipo: 'sugestoes', plano })
  }, [])

  // Primeira análise ao abrir a tela. Sem setState síncrono: o estado inicial já é "analisando"
  useEffect(() => {
    let ativo = true
    invoke<Plano>('gerar_plano_limpeza').then(
      plano => ativo && aplicarPlano(plano),
      erro => ativo && setFase({ tipo: 'erro', mensagem: mensagemDe(erro) }),
    )
    return () => {
      ativo = false
    }
  }, [aplicarPlano])

  // Nova análise pedida pelo usuário (Tentar de novo, Analisar de novo, Concluir)
  const analisar = useCallback(async () => {
    setErroAcao(null)
    setFase({ tipo: 'analisando' })
    try {
      aplicarPlano(await invoke<Plano>('gerar_plano_limpeza'))
    } catch (erro) {
      setFase({ tipo: 'erro', mensagem: mensagemDe(erro) })
    }
  }, [aplicarPlano])

  const alternarItem = useCallback((id: number) => {
    setSelecionados(atual => {
      const novo = new Set(atual)
      if (!novo.delete(id)) novo.add(id)
      return novo
    })
  }, [])

  const marcarCategoria = useCallback(
    (categoria: Categoria, marcar: boolean) => {
      if (fase.tipo !== 'sugestoes') return
      const ids = fase.plano.itens.filter(i => i.categoria === categoria && podeMover(i)).map(i => i.id)
      setSelecionados(atual => {
        const novo = new Set(atual)
        for (const id of ids) {
          if (marcar) novo.add(id)
          else novo.delete(id)
        }
        return novo
      })
    },
    [fase],
  )

  // Ação em andamento. Ref (e não só `fase`) porque dois cliques seguidos chegam antes de nova renderização
  const ocupada = useRef(false)

  // Roda uma ação do backend; se falhar, volta para a lista com o erro à vista. Com outra ação
  // em andamento ignora a chamada: o backend recusaria e o "voltar" recolocaria "executando"
  const executar = useCallback(
    async <T,>(ao: (plano: Plano | null) => Promise<T>, terminar: (r: T) => FaseLimpeza) => {
      if (ocupada.current) return
      ocupada.current = true
      const plano = fase.tipo === 'sugestoes' ? fase.plano : null
      const antes = fase
      setErroAcao(null)
      setProgresso(null)
      setFase({ tipo: 'executando', plano })
      // O evento é só para mostrar o andamento; se falhar, o resultado final vem do command
      let ativo = true
      const registro = listen<unknown>('limpeza-progresso', ({ payload }) => {
        if (ativo && progressoLimpezaValido(payload)) setProgresso(payload)
      }).catch(() => () => {})
      try {
        setFase(terminar(await ao(plano)))
      } catch (erro) {
        setFase(antes)
        setErroAcao(mensagemDe(erro))
      } finally {
        ativo = false
        void registro.then(parar => parar())
        ocupada.current = false
      }
    },
    [fase],
  )

  const moverParaLixeira = useCallback(
    () =>
      executar(
        () => invoke<ResultadoLimpeza>('executar_limpeza', { ids: [...selecionados] }),
        resultado => ({ tipo: 'resultado', modo: 'mover', resultado }),
      ),
    [executar, selecionados],
  )

  /** `confirmado` só vem do botão da caixa extra; o backend recusa sem ele (RN23b.8) */
  const apagarDeVez = useCallback(
    (ids: number[]) =>
      executar(
        () => invoke<ResultadoLimpeza>('apagar_de_vez_limpeza', { ids, confirmado: true }),
        resultado => ({ tipo: 'resultado', modo: 'apagar', resultado }),
      ),
    [executar],
  )

  const desfazer = useCallback(
    (limpezaId: number) =>
      executar(
        () => invoke<ResultadoDesfazer>('desfazer_limpeza', { limpezaId }),
        resultado => ({ tipo: 'desfeito', resultado }),
      ),
    [executar],
  )

  return { fase, selecionados, erroAcao, progresso, analisar, alternarItem, marcarCategoria, moverParaLixeira, apagarDeVez, desfazer }
}

export type EstadoHistorico =
  | { tipo: 'carregando' }
  | { tipo: 'erro'; mensagem: string }
  | { tipo: 'pronto'; registros: RegistroLimpeza[] }

/** Registro das limpezas dos últimos 30 dias (RN23b.4); recarrega quando `versao` muda */
export function useHistoricoLimpeza(versao: unknown) {
  const [estado, setEstado] = useState<EstadoHistorico>({ tipo: 'carregando' })

  useEffect(() => {
    let ativo = true
    invoke<RegistroLimpeza[]>('get_historico_limpeza').then(
      registros => ativo && setEstado({ tipo: 'pronto', registros }),
      erro => ativo && setEstado({ tipo: 'erro', mensagem: mensagemDe(erro) }),
    )
    return () => {
      ativo = false
    }
  }, [versao])

  return estado
}
