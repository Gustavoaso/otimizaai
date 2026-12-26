import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

// Estado da leitura de sensores com administrador (RN30, D-092). Espelha `EstadoSensores` de coleta/sensores_helper.rs.
// A leitura liga sozinha: a tela só mostra o estado, sem comando para ligar ou desligar.
export type EstadoSensores =
  | { estado: 'inativo' }
  | { estado: 'iniciando' }
  | { estado: 'ativo' }
  | { estado: 'erro'; motivo: string }

const ESTADOS = ['inativo', 'iniciando', 'ativo', 'erro']
const INTERVALO_MS = 2000

/** Resposta de fora (command) que não bate com o contrato vira "inativo", nunca estado inventado */
export function lerEstado(valor: unknown): EstadoSensores {
  if (typeof valor !== 'object' || valor === null) return { estado: 'inativo' }
  const { estado, motivo } = valor as { estado?: unknown; motivo?: unknown }
  if (typeof estado !== 'string' || !ESTADOS.includes(estado)) return { estado: 'inativo' }
  if (estado === 'erro') return { estado, motivo: typeof motivo === 'string' ? motivo : '' }
  return { estado } as EstadoSensores
}

/** Textos dos motivos de erro que o Rust devolve */
export function textoErroSensores(motivo: string): string {
  switch (motivo) {
    case 'auxiliar_ausente':
      return 'o programa de leitura de sensores não está instalado junto com o app.'
    case 'fora_do_program_files':
      return 'o app precisa estar instalado em Program Files (instalação para todos os usuários) para esta leitura funcionar com segurança.'
    case 'tarefa_nao_iniciou':
      return 'o Windows não iniciou a tarefa de sensores. Reinstale o app; em conta de usuário padrão (sem administrador) esta leitura não funciona.'
    case 'auxiliar_nao_subiu':
      return 'o programa de leitura não respondeu em cerca de 10 segundos; o app tenta de novo em instantes.'
    case 'auxiliar_parou':
      return 'o programa de leitura de sensores parou; o app tenta de novo em instantes.'
    default:
      return 'não foi possível iniciar a leitura de sensores.'
  }
}

/** Estado da leitura de sensores, atualizado a cada 2 s (o auxiliar sobe e cai fora da tela) */
export function useSensores(): EstadoSensores {
  const [estado, setEstado] = useState<EstadoSensores>({ estado: 'inativo' })

  useEffect(() => {
    let vivo = true
    const ler = () =>
      invoke<unknown>('get_estado_sensores').then(
        v => vivo && setEstado(lerEstado(v)),
        () => {},
      )
    void ler()
    const id = setInterval(ler, INTERVALO_MS)
    return () => {
      vivo = false
      clearInterval(id)
    }
  }, [])

  return estado
}
