import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { consultarHistoricoHoras, type HoraHistorico } from './useHistoricoHoras'
import { useDiagnostico } from './useDiagnostico'
import { JANELA_PADRAO_SEGUNDOS } from './diagnostico-limiares'
import type { ItemAjuste } from './otimizacoes'

// Dados só de leitura que a sidebar mostra: tempo gravado e contadores das ferramentas (D-087)

// PREMISSA: relê o banco a cada minuto; a soma por hora é agregada no SQLite e custa pouco (RN11)
export const RELEITURA_SIDEBAR_MS = 60_000

// 1 amostra por segundo (RN01); sem amostra não há tempo gravado
export function segundosGravados(horas: readonly HoraHistorico[]): number {
  return horas.reduce((soma, h) => soma + (Number.isFinite(h.amostras) && h.amostras > 0 ? h.amostras : 0), 0)
}

// "18:42" = 18 h e 42 min gravados; nunca passa de 24:00 (a janela do histórico)
export function formatarGravado(segundos: number): string {
  const minutos = Math.floor(Math.min(Math.max(segundos, 0), 24 * 3600) / 60)
  const h = Math.floor(minutos / 60)
  const m = minutos % 60
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
}

// Ajustes que o app consegue ler e que ainda não estão aplicados
export function ajustesPendentes(lista: unknown): number {
  if (!Array.isArray(lista)) return 0
  return (lista as ItemAjuste[]).filter((a) => a && a.aplicado === false && a.erro_leitura == null).length
}

export type TempoGravado =
  | { estado: 'carregando' }
  | { estado: 'indisponivel' }
  | { estado: 'pronto'; segundos: number }

export function useTempoGravado(): TempoGravado {
  const [tempo, setTempo] = useState<TempoGravado>({ estado: 'carregando' })

  useEffect(() => {
    let ativo = true
    const ler = async () => {
      try {
        const horas = await consultarHistoricoHoras('cpu_uso')
        if (ativo) setTempo(Array.isArray(horas) ? { estado: 'pronto', segundos: segundosGravados(horas) } : { estado: 'indisponivel' })
      } catch {
        if (ativo) setTempo({ estado: 'indisponivel' })
      }
    }
    void ler()
    const timer = setInterval(ler, RELEITURA_SIDEBAR_MS)
    return () => {
      ativo = false
      clearInterval(timer)
    }
  }, [])

  return tempo
}

export interface ContagensSidebar {
  /** Achados Crítico ou Atenção do Diagnóstico na janela padrão (Info não conta, como no "tudo certo", RN28.6); null = sem número */
  diagnostico: number | null
  /** Ajustes de Otimizações ainda não aplicados; null = sem número a mostrar */
  otimizacoes: number | null
}

// `telaAtiva` entra só para reler os ajustes quando o usuário volta de Otimizações
export function useContagensSidebar(telaAtiva: string): ContagensSidebar {
  const diagnostico = useDiagnostico(JANELA_PADRAO_SEGUNDOS)
  const [pendentes, setPendentes] = useState<number | null>(null)

  useEffect(() => {
    let ativo = true
    const ler = async () => {
      try {
        const lista = await invoke<unknown>('get_ajustes')
        if (ativo) setPendentes(Array.isArray(lista) ? ajustesPendentes(lista) : null)
      } catch {
        if (ativo) setPendentes(null)
      }
    }
    void ler()
    const timer = setInterval(ler, RELEITURA_SIDEBAR_MS)
    return () => {
      ativo = false
      clearInterval(timer)
    }
  }, [telaAtiva])

  const achados = diagnostico.estado === 'pronto' ? diagnostico.resultado.achados.filter((a) => a.gravidade !== 'info').length : 0
  return { diagnostico: achados > 0 ? achados : null, otimizacoes: pendentes != null && pendentes > 0 ? pendentes : null }
}
