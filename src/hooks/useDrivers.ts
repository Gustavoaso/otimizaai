import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { resultadoValido, type ResultadoDrivers } from './drivers'
import type { Carga } from './useOtimizacoes'

/** Lê os drivers instalados (RN24c.1) quando a seção aparece. Só leitura: nada é baixado nem instalado */
export function useDrivers() {
  const [carga, setCarga] = useState<Carga<ResultadoDrivers>>({ tipo: 'carregando' })
  const [leitura, setLeitura] = useState(0)

  useEffect(() => {
    let ativo = true
    invoke<unknown>('get_drivers').then(
      valor => {
        if (!ativo) return
        setCarga(resultadoValido(valor) ? { tipo: 'pronto', dados: valor } : { tipo: 'erro', mensagem: 'A resposta da leitura veio num formato inesperado.' })
      },
      () => ativo && setCarga({ tipo: 'erro', mensagem: 'A leitura parou de forma inesperada.' }),
    )
    return () => {
      ativo = false
    }
  }, [leitura])

  const recarregar = useCallback(() => {
    setCarga({ tipo: 'carregando' })
    setLeitura(n => n + 1)
  }, [])

  return { carga, recarregar }
}
