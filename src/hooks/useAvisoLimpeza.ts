import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { agoraLocal, LIMITE_PADRAO_MB, type ConfigAutomatica } from './limpeza'

// PREMISSA: o app pergunta ao backend a cada 60 s se é hora do aviso (ele só age no sábado a
// partir das 10:00 e uma vez por dia). Confirmar com: dono
const INTERVALO_MS = 60_000

/** Montado uma vez no App: o aviso semanal precisa rodar em qualquer tela (RN23b.9) */
export function useAvisoSemanalLimpeza() {
  useEffect(() => {
    // Varredura lenta: não empilha outra pergunta enquanto a anterior não respondeu
    let perguntando = false
    const verificar = () => {
      if (perguntando) return
      perguntando = true
      // Sem aviso nem erro visível: falhar aqui só adia o aviso para a próxima checagem
      invoke('verificar_aviso_limpeza', { agoraLocal: agoraLocal(new Date()) })
        .catch(() => {})
        .finally(() => {
          perguntando = false
        })
    }
    verificar()
    const timer = setInterval(verificar, INTERVALO_MS)
    return () => clearInterval(timer)
  }, [])
}

const PADRAO: ConfigAutomatica = { ativa: false, modo: 'so_aviso', limite_mb: LIMITE_PADRAO_MB }

export type EstadoConfig = 'carregando' | 'pronta' | 'erro'

/** Configuração do aviso semanal ("Só aviso"); desligada por padrão */
export function useConfigAvisoLimpeza() {
  const [config, setConfig] = useState<ConfigAutomatica>(PADRAO)
  const [estado, setEstado] = useState<EstadoConfig>('carregando')
  const [erroSalvar, setErroSalvar] = useState<string | null>(null)

  useEffect(() => {
    let ativo = true
    invoke<ConfigAutomatica>('get_config_limpeza_automatica').then(
      c => {
        if (!ativo) return
        setConfig(c)
        setEstado('pronta')
      },
      () => ativo && setEstado('erro'),
    )
    return () => {
      ativo = false
    }
  }, [])

  /** Devolve true se o backend gravou; o valor mostrado só muda depois disso */
  const salvar = useCallback(async (nova: ConfigAutomatica): Promise<boolean> => {
    setErroSalvar(null)
    try {
      setConfig(await invoke<ConfigAutomatica>('salvar_config_limpeza_automatica', { config: nova }))
      return true
    } catch (erro) {
      setErroSalvar(typeof erro === 'string' && erro ? erro : 'Não foi possível guardar a configuração.')
      return false
    }
  }, [])

  return { config, estado, erroSalvar, salvar }
}
