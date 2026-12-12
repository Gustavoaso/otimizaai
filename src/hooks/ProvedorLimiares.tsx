import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { CHAVES_LIMIAR, CRITICO_PADRAO, montarLimiares, type Criticos } from '../components/Detalhe/regras-detalhe'
import { ContextoLimiares } from './limiares'

const ERRO_GENERICO = 'Não foi possível guardar os limites. Tente de novo; se persistir, feche e abra o OtimizaAí.'

// Só aceita a resposta do Rust se vier completa; senão ficam os valores que já valiam
function comoCriticos(resposta: unknown): Criticos | null {
  if (typeof resposta !== 'object' || resposta === null) return null
  const campos = resposta as Record<string, unknown>
  if (!CHAVES_LIMIAR.every((chave) => typeof campos[chave] === 'number')) return null
  return Object.fromEntries(CHAVES_LIMIAR.map((chave) => [chave, campos[chave]])) as Criticos
}

// Os limites Críticos em vigor (RN18): lidos do Rust ao abrir e trocados quando a tela salva
export function ProvedorLimiares({ children }: { children: ReactNode }) {
  const [criticos, setCriticos] = useState<Criticos>(CRITICO_PADRAO)

  useEffect(() => {
    invoke('get_limiares')
      .then((resposta) => {
        const lidos = comoCriticos(resposta)
        if (lidos) setCriticos(lidos)
      })
      .catch(() => undefined) // sem leitura valem os padrões
  }, [])

  const enviar = useCallback(async (comando: string, argumentos?: Record<string, unknown>) => {
    try {
      const salvos = comoCriticos(await invoke(comando, argumentos))
      if (!salvos) return ERRO_GENERICO
      setCriticos(salvos)
      return null
    } catch (erro) {
      return typeof erro === 'string' ? erro : ERRO_GENERICO
    }
  }, [])

  const valor = useMemo(
    () => ({
      criticos,
      limiares: montarLimiares(criticos),
      salvar: (novos: Criticos) => enviar('salvar_limiares', { limiares: novos }),
      restaurar: () => enviar('restaurar_limiares'),
    }),
    [criticos, enviar],
  )

  return <ContextoLimiares.Provider value={valor}>{children}</ContextoLimiares.Provider>
}
