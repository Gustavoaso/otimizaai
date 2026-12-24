import { useEffect, useState } from 'react'
import { consultarHistoricoHoras, type HoraHistorico } from './useHistoricoHoras'

export type SerieHoras =
  | { estado: 'carregando' }
  | { estado: 'indisponivel' }
  | { estado: 'pronto'; horas: HoraHistorico[]; lidoEm: number }

// As últimas 24 h de um tipo, resumidas por hora no banco (RN28.8): não traz ~86 mil linhas à tela.
// `ativo` falso não consulta nada (a janela de 24 h só é lida quando está à vista).
export function useSerieHoras(tipo: string, ativo: boolean, releituraMs: number): SerieHoras {
  const [leitura, setLeitura] = useState<{ tipo: string; serie: SerieHoras } | null>(null)

  useEffect(() => {
    if (!ativo) return
    let vivo = true
    const ler = async () => {
      let serie: SerieHoras
      try {
        const horas = await consultarHistoricoHoras(tipo)
        serie = Array.isArray(horas) ? { estado: 'pronto', horas, lidoEm: Math.floor(Date.now() / 1000) } : { estado: 'indisponivel' }
      } catch {
        serie = { estado: 'indisponivel' }
      }
      if (vivo) setLeitura({ tipo, serie })
    }
    void ler()
    const timer = setInterval(ler, releituraMs)
    return () => {
      vivo = false
      clearInterval(timer)
    }
  }, [tipo, ativo, releituraMs])

  return ativo && leitura?.tipo === tipo ? leitura.serie : { estado: 'carregando' }
}
