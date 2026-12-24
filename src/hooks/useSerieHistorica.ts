import { useEffect, useState } from 'react'
import { consultarHistorico, type PontoHistorico } from './useHistorico'

// PREMISSA: numa janela de 5 min, reler o banco a cada 5 s basta e poupa CPU (RN11)
export const RELEITURA_MS = 5000

export type SerieHistorica =
  | { estado: 'carregando' }
  | { estado: 'indisponivel' }
  | { estado: 'pronto'; pontos: PontoHistorico[]; lidoEm: number }

export function useSerieHistorica(tipo: string, janelaSegundos: number, releituraMs = RELEITURA_MS): SerieHistorica {
  const [leitura, setLeitura] = useState<{ tipo: string; serie: SerieHistorica } | null>(null)

  useEffect(() => {
    let ativo = true
    const ler = async () => {
      let serie: SerieHistorica
      try {
        const pontos = await consultarHistorico(tipo, janelaSegundos)
        serie = { estado: 'pronto', pontos, lidoEm: Math.floor(Date.now() / 1000) }
      } catch {
        serie = { estado: 'indisponivel' }
      }
      if (ativo) setLeitura({ tipo, serie })
    }

    ler()
    const timer = setInterval(ler, releituraMs)
    return () => {
      ativo = false
      clearInterval(timer)
    }
  }, [tipo, janelaSegundos, releituraMs])

  // Leitura de outro tipo não vale para este
  return leitura?.tipo === tipo ? leitura.serie : { estado: 'carregando' }
}
