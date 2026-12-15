import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

/** "windows", "macos" ou "linux"; `null` enquanto não responde (ou se o command falhar) */
export function usePlataforma(): string | null {
  const [plataforma, setPlataforma] = useState<string | null>(null)
  useEffect(() => {
    let ativo = true
    invoke<string>('get_plataforma').then(
      valor => ativo && typeof valor === 'string' && setPlataforma(valor),
      () => {},
    )
    return () => {
      ativo = false
    }
  }, [])
  return plataforma
}
