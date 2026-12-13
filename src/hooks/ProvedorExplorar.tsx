import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import {
  ContextoExplorar,
  type Atalho,
  type ErroVarredura,
  type Fase,
  type Nivel,
  type FimVarredura,
  type Progresso,
  type Recente,
} from './explorar'

const ERRO_GENERICO = 'Não foi possível ler a pasta. Tente de novo ou escolha outra.'

// O Rust devolve o erro da varredura como objeto; qualquer outra coisa vira erro de leitura genérico
function comoErro(erro: unknown, caminho: string): ErroVarredura {
  if (typeof erro === 'object' && erro !== null && 'tipo' in erro && 'mensagem' in erro) {
    return erro as ErroVarredura
  }
  return { tipo: 'leitura', mensagem: typeof erro === 'string' ? erro : ERRO_GENERICO, caminho }
}

/**
 * Estado do Explorar disco, acima das telas: a varredura segue em segundo plano (e o resultado
 * continua à espera) mesmo que o usuário vá para outra tela e volte.
 */
export function ProvedorExplorar({ children }: { children: ReactNode }) {
  const [fase, setFase] = useState<Fase>({ tipo: 'inicio' })
  const [atalhos, setAtalhos] = useState<Atalho[]>([])
  const [recentes, setRecentes] = useState<Recente[]>([])
  const [erroAcao, setErroAcao] = useState<string | null>(null)
  // Os eventos chegam fora do ciclo do React: leem a fase por aqui
  const faseRef = useRef(fase)
  useEffect(() => {
    faseRef.current = fase
  }, [fase])

  const carregarRecentes = useCallback(async () => {
    try {
      const lista = await invoke<Recente[]>('get_recentes_explorar')
      setRecentes(lista)
    } catch {
      setRecentes([]) // sem a lista a tela só não mostra "Varreduras recentes"
    }
  }, [])

  useEffect(() => {
    invoke<Atalho[]>('get_atalhos_explorar').then(setAtalhos, () => setAtalhos([]))
    invoke<Recente[]>('get_recentes_explorar').then(setRecentes, () => setRecentes([]))
  }, [])

  const aoTerminar = useCallback(
    async (fim: FimVarredura) => {
      const atual = faseRef.current
      if (atual.tipo !== 'varrendo') return
      if (fim.estado === 'falhou') {
        setFase({
          tipo: 'erro',
          erro: { tipo: 'leitura', mensagem: fim.mensagem ?? ERRO_GENERICO, caminho: atual.caminho },
        })
        return
      }
      try {
        const nivel = await invoke<Nivel>('explorar_nivel', { id: 0 })
        setFase({
          tipo: 'resultado',
          caminho: atual.caminho,
          nivel,
          fim,
          percentual: atual.progresso?.percentual ?? null,
        })
        if (fim.estado === 'concluida') void carregarRecentes()
      } catch (erro) {
        setFase({ tipo: 'erro', erro: comoErro(erro, atual.caminho) })
      }
    },
    [carregarRecentes],
  )

  useEffect(() => {
    let ativo = true
    const desfazer: (() => void)[] = []
    const registrar = (promessa: Promise<() => void>) =>
      promessa.then((parar) => (ativo ? desfazer.push(parar) : parar())).catch(() => undefined)
    void registrar(
      listen<Progresso>('explorar-progresso', ({ payload }) =>
        setFase((f) => (f.tipo === 'varrendo' ? { ...f, progresso: payload } : f)),
      ),
    )
    void registrar(listen<FimVarredura>('explorar-fim', ({ payload }) => void aoTerminar(payload)))
    return () => {
      ativo = false
      desfazer.forEach((parar) => parar())
    }
  }, [aoTerminar])

  const analisar = useCallback(async (caminho: string) => {
    setErroAcao(null)
    setFase({ tipo: 'varrendo', caminho, progresso: null, retomada: false })
    try {
      await invoke('iniciar_varredura', { caminho })
    } catch (erro) {
      setFase({ tipo: 'erro', erro: comoErro(erro, caminho) })
    }
  }, [])

  const escolherPasta = useCallback(async () => {
    setErroAcao(null)
    try {
      const escolhida = await open({ directory: true, multiple: false, title: 'Escolher pasta para analisar' })
      if (typeof escolhida === 'string') await analisar(escolhida)
    } catch {
      setErroAcao('Não foi possível abrir o seletor de pastas.')
    }
  }, [analisar])

  const cancelar = useCallback(() => {
    void invoke('cancelar_varredura').catch(() => undefined)
  }, [])

  const continuar = useCallback(async () => {
    const atual = faseRef.current
    if (atual.tipo !== 'resultado') return
    setErroAcao(null)
    setFase({ tipo: 'varrendo', caminho: atual.caminho, progresso: null, retomada: true })
    try {
      await invoke('continuar_varredura')
    } catch (erro) {
      setFase({ tipo: 'erro', erro: comoErro(erro, atual.caminho) })
    }
  }, [])

  const abrirPasta = useCallback(async (id: number) => {
    setErroAcao(null)
    try {
      const nivel = await invoke<Nivel>('explorar_nivel', { id })
      setFase((f) => (f.tipo === 'resultado' ? { ...f, nivel } : f))
    } catch (erro) {
      setErroAcao(typeof erro === 'string' ? erro : ERRO_GENERICO)
    }
  }, [])

  const acaoAvulsa = useCallback(async (comando: string, args?: Record<string, unknown>) => {
    setErroAcao(null)
    try {
      await invoke(comando, args)
    } catch (erro) {
      setErroAcao(typeof erro === 'string' ? erro : 'Não foi possível concluir a ação.')
    }
  }, [])

  const valor = useMemo(
    () => ({
      fase,
      atalhos,
      recentes,
      erroAcao,
      escolherPasta,
      analisar,
      cancelar,
      continuar,
      abrirPasta,
      voltarAoInicio: () => {
        setErroAcao(null)
        setFase({ tipo: 'inicio' })
      },
      mostrarNoExplorador: (id: number) => acaoAvulsa('mostrar_no_explorador', { id }),
      abrirAjustesPrivacidade: () => acaoAvulsa('abrir_ajustes_privacidade'),
    }),
    [fase, atalhos, recentes, erroAcao, escolherPasta, analisar, cancelar, continuar, abrirPasta, acaoAvulsa],
  )

  return <ContextoExplorar.Provider value={valor}>{children}</ContextoExplorar.Provider>
}
