import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { emAndamento, listaDnsValida, type ListaDns, type ServidorDns } from './dns'
import { mensagemDe } from './otimizacoes'
import type { Carga } from './useOtimizacoes'

const INTERVALO_MS = 1000

/**
 * DNS por adaptador (RN24c.2). Lê quando a seção aparece e, enquanto há UAC aberto ou contagem de 60 s,
 * relê a cada segundo: o backend é quem conta e confirma pela leitura. A tela só manda o id do
 * adaptador e um servidor da lista fechada.
 */
export function useDns() {
  const [carga, setCarga] = useState<Carga<ListaDns>>({ tipo: 'carregando' })
  const [erro, setErro] = useState<string | null>(null)

  const buscar = useCallback(
    () =>
      invoke<unknown>('get_dns').then(
        (v): Carga<ListaDns> => (listaDnsValida(v) ? { tipo: 'pronto', dados: v } : { tipo: 'erro', mensagem: 'A resposta da leitura veio num formato inesperado.' }),
        (e): Carga<ListaDns> => ({ tipo: 'erro', mensagem: mensagemDe(e) }),
      ),
    [],
  )
  const ler = useCallback(async () => setCarga(await buscar()), [buscar])

  useEffect(() => {
    void buscar().then(setCarga)
  }, [buscar])

  const trabalhando = carga.tipo === 'pronto' && carga.dados.adaptadores.some(emAndamento)
  useEffect(() => {
    if (!trabalhando) return
    const t = setInterval(() => void ler(), INTERVALO_MS)
    return () => clearInterval(t)
  }, [trabalhando, ler])

  const executar = useCallback(
    async (comando: string, adaptador: string, extra: Record<string, string> = {}) => {
      setErro(null)
      try {
        await invoke(comando, { adaptador, ...extra })
      } catch (e) {
        setErro(mensagemDe(e))
      }
      await ler()
    },
    [ler],
  )

  const recarregar = useCallback(async () => {
    setCarga({ tipo: 'carregando' })
    await ler()
  }, [ler])

  return {
    carga,
    erro,
    recarregar,
    trocar: (adaptador: string, servidor: ServidorDns) => executar('trocar_dns', adaptador, { servidor }),
    manter: (adaptador: string) => executar('manter_dns', adaptador),
    voltar: (adaptador: string) => executar('voltar_dns', adaptador),
    desfazer: (adaptador: string) => executar('desfazer_dns', adaptador),
    dispensar: (adaptador: string) => executar('dispensar_dns', adaptador),
  }
}
