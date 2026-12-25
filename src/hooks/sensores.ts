import { useCallback, useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

// Estado da leitura de sensores com administrador (RN30). Espelha `EstadoSensores` de coleta/sensores_helper.rs.
export type EstadoSensores =
  | { estado: 'inativo' }
  | { estado: 'aguardando_uac' }
  | { estado: 'ativo' }
  | { estado: 'recusado' }
  | { estado: 'erro'; motivo: string }

const ESTADOS = ['inativo', 'aguardando_uac', 'ativo', 'recusado', 'erro']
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
      return 'o app precisa estar instalado em Program Files (instalação para todos os usuários) para ativar esta leitura com segurança.'
    case 'sensores_nao_abriram':
      return 'o driver de sensores não carregou neste computador.'
    case 'auxiliar_encerrou':
      return 'o programa de leitura de sensores parou sozinho.'
    case 'encerrando_anterior':
      return 'a leitura anterior ainda está encerrando; tente de novo em alguns segundos.'
    case 'so_windows':
      return 'a leitura de sensores com administrador só existe no Windows.'
    case 'nao_iniciou':
    case 'powershell':
    case 'powershell_encerrado':
      return 'o Windows não conseguiu iniciar o programa de leitura.'
    default:
      return 'erro ao iniciar a leitura de sensores.'
  }
}

/** Estado da leitura de sensores, atualizado a cada 2 s (o UAC e a queda do auxiliar acontecem fora da tela) */
export function useSensores() {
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

  const chamar = useCallback(
    (comando: 'ativar_sensores' | 'desativar_sensores') =>
      invoke<unknown>(comando).then(
        v => setEstado(lerEstado(v)),
        () => setEstado({ estado: 'erro', motivo: 'nao_iniciou' }),
      ),
    [],
  )

  return {
    estado,
    ativar: useCallback(() => chamar('ativar_sensores'), [chamar]),
    desativar: useCallback(() => chamar('desativar_sensores'), [chamar]),
  }
}
