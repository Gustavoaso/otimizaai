import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { ContextoTema, comoEscolhaTema, resolverTema, type EscolhaTema } from './tema'

const CONSULTA_CLARO = '(prefers-color-scheme: light)'
const ERRO_GENERICO = 'Não foi possível guardar o tema. Tente de novo; se persistir, feche e abra o OtimizaAí.'

// Sem matchMedia (ou sem resposta) o computador conta como escuro, o padrão
const consultaSistema = () => (typeof window.matchMedia === 'function' ? window.matchMedia(CONSULTA_CLARO) : null)

// O tema em vigor (RN19): a escolha vem do Rust ao abrir; o atributo data-tema no <html> liga as variáveis do CSS
export function ProvedorTema({ children }: { children: ReactNode }) {
  const [escolha, setEscolha] = useState<EscolhaTema>('escuro')
  const [sistemaClaro, setSistemaClaro] = useState(() => consultaSistema()?.matches ?? false)

  useEffect(() => {
    invoke('get_tema')
      .then((resposta) => {
        const lida = comoEscolhaTema(resposta)
        if (lida) setEscolha(lida)
      })
      .catch(() => undefined) // sem leitura vale o padrão
  }, [])

  useEffect(() => {
    const consulta = consultaSistema()
    if (!consulta) return
    const aoMudar = (evento: MediaQueryListEvent) => setSistemaClaro(evento.matches)
    consulta.addEventListener('change', aoMudar)
    return () => consulta.removeEventListener('change', aoMudar)
  }, [])

  const aplicado = resolverTema(escolha, sistemaClaro)

  useEffect(() => {
    document.documentElement.dataset.tema = aplicado
  }, [aplicado])

  const salvar = useCallback(async (nova: EscolhaTema) => {
    try {
      const salva = comoEscolhaTema(await invoke('salvar_tema', { tema: nova }))
      if (!salva) return ERRO_GENERICO
      setEscolha(salva)
      return null
    } catch (erro) {
      return typeof erro === 'string' ? erro : ERRO_GENERICO
    }
  }, [])

  const valor = useMemo(() => ({ escolha, aplicado, salvar }), [escolha, aplicado, salvar])

  return <ContextoTema.Provider value={valor}>{children}</ContextoTema.Provider>
}
