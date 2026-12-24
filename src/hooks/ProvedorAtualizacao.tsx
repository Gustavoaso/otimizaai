import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { getVersion } from '@tauri-apps/api/app'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { usePlataforma } from './usePlataforma'
import {
  ContextoAtualizacao,
  INTERVALO_VERIFICACAO_MS,
  PRAZO_VERIFICACAO_MS,
  aplicarEvento,
  haVersaoNova,
  textoErro,
  type ConfigAtualizacao,
  type FaseAtualizacao,
} from './atualizacao'

const ERRO_CONFIG = 'Não foi possível guardar a escolha. Tente de novo; se persistir, feche e abra o OtimizaAí.'

function comoConfig(valor: unknown): ConfigAtualizacao | null {
  if (typeof valor !== 'object' || valor === null) return null
  const { automatica, respondido } = valor as Record<string, unknown>
  return typeof automatica === 'boolean' && typeof respondido === 'boolean' ? { automatica, respondido } : null
}

// A atualização em vigor (RN29): quem consulta o GitHub, baixa e instala. Nada baixa nem instala
// sem clique; só a consulta de versão pode rodar sozinha, e só se o usuário ligou (RN29.2).
export function ProvedorAtualizacao({ children }: { children: ReactNode }) {
  const plataforma = usePlataforma()
  const suportado = plataforma === null ? null : plataforma === 'windows'
  const [versaoAtual, setVersaoAtual] = useState<string | null>(null)
  const [config, setConfig] = useState<ConfigAtualizacao | null>(null)
  const [fase, setFase] = useState<FaseAtualizacao>({ tipo: 'ocioso' })
  const [erro, setErro] = useState<string | null>(null)
  const faseRef = useRef(fase)
  const updateRef = useRef<Update | null>(null)

  const mudarFase = useCallback((nova: FaseAtualizacao) => {
    faseRef.current = nova
    setFase(nova)
  }, [])

  useEffect(() => {
    getVersion().then(
      (v) => typeof v === 'string' && setVersaoAtual(v),
      () => undefined,
    )
    invoke('get_config_atualizacao').then(
      (c) => setConfig(comoConfig(c)),
      () => undefined, // sem leitura vale o padrão: desligada
    )
  }, [])

  const verificar = useCallback(async () => {
    const atual = faseRef.current.tipo
    if (atual === 'verificando' || atual === 'baixando' || atual === 'pronto') return
    const anterior = faseRef.current
    setErro(null)
    mudarFase({ tipo: 'verificando' })
    try {
      const achada = await check({ timeout: PRAZO_VERIFICACAO_MS })
      if (achada && haVersaoNova(achada.currentVersion, achada.version)) {
        updateRef.current = achada
        mudarFase({ tipo: 'disponivel', versao: achada.version, notas: achada.body?.trim() || null })
      } else {
        updateRef.current = null
        mudarFase({ tipo: 'atualizado' })
      }
    } catch (e) {
      // O que já se sabia fica (RN29.5): uma versão achada antes segue disponível
      mudarFase(anterior.tipo === 'disponivel' ? anterior : { tipo: 'ocioso' })
      setErro(textoErro(e))
    }
  }, [mudarFase])

  const automatica = config?.automatica === true && suportado === true
  useEffect(() => {
    if (!automatica) return
    // Primeira consulta num timer (não direto no efeito) para não disparar setState em cascata
    const inicio = setTimeout(() => void verificar(), 0)
    const id = setInterval(() => void verificar(), INTERVALO_VERIFICACAO_MS)
    return () => {
      clearTimeout(inicio)
      clearInterval(id)
    }
  }, [automatica, verificar])

  const instalar = useCallback(async () => {
    const atual = faseRef.current
    const update = updateRef.current
    if (atual.tipo !== 'disponivel' || !update) return
    setErro(null)
    try {
      const motivo = await invoke<string | null>('get_bloqueio_atualizacao')
      if (typeof motivo === 'string') {
        setErro(motivo)
        return
      }
    } catch {
      setErro('Não foi possível conferir se há alguma operação em andamento. Tente de novo.')
      return
    }
    let progresso = { baixado: 0, total: null as number | null }
    mudarFase({ tipo: 'baixando', versao: atual.versao, ...progresso })
    try {
      await update.downloadAndInstall((evento) => {
        progresso = aplicarEvento(progresso, evento)
        mudarFase({ tipo: 'baixando', versao: atual.versao, ...progresso })
      })
      mudarFase({ tipo: 'pronto', versao: atual.versao })
    } catch (e) {
      mudarFase(atual)
      setErro(textoErro(e))
    }
  }, [mudarFase])

  const reiniciar = useCallback(async () => {
    setErro(null)
    try {
      await invoke('reiniciar_app')
    } catch (e) {
      setErro(typeof e === 'string' ? e : 'Não foi possível reiniciar. Feche e abra o OtimizaAí.')
    }
  }, [])

  const definirAutomatica = useCallback(async (valor: boolean) => {
    try {
      const salva = comoConfig(await invoke('salvar_config_atualizacao', { automatica: valor }))
      if (!salva) return ERRO_CONFIG
      setConfig(salva)
      return null
    } catch (e) {
      return typeof e === 'string' ? e : ERRO_CONFIG
    }
  }, [])

  const valor = useMemo(
    () => ({ suportado, versaoAtual, fase, erro, config, verificar, instalar, reiniciar, definirAutomatica }),
    [suportado, versaoAtual, fase, erro, config, verificar, instalar, reiniciar, definirAutomatica],
  )

  return <ContextoAtualizacao.Provider value={valor}>{children}</ContextoAtualizacao.Provider>
}
