// Tipos dos drivers (RN24c.1), iguais ao que o Rust devolve em src-tauri/src/drivers/regras.rs e comandos.rs.

export type CategoriaDriver = 'video' | 'rede' | 'audio' | 'outro'

export interface LinkOficial {
  /** "Página oficial da NVIDIA" */
  rotulo: string
  /** "nvidia.com": aparece ao lado do texto do link */
  dominio: string
  url: string
}

export interface DriverVisivel {
  nome: string
  fabricante: string | null
  versao: string
  /** AAAA-MM-DD */
  data: string
  /** `null` quando o Windows não informou */
  assinado: boolean | null
  categoria: CategoriaDriver
  link: LinkOficial | null
}

export type ResultadoDrivers =
  | { estado: 'lido'; drivers: DriverVisivel[] }
  | { estado: 'so_windows' }
  | { estado: 'erro'; motivo: string; termo: string }

/** AAAA-MM-DD -> DD/MM/AAAA; texto fora do formato volta como veio */
export function formatarDataDriver(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso)
  return m ? `${m[3]}/${m[2]}/${m[1]}` : iso
}

/** O link só abre se for HTTPS; o endereço vem de uma lista fixa do Rust, mas a tela confere de novo */
export function linkSeguro(link: LinkOficial | null): LinkOficial | null {
  return link && link.url.startsWith('https://') ? link : null
}

export function resultadoValido(valor: unknown): valor is ResultadoDrivers {
  if (typeof valor !== 'object' || valor === null) return false
  const v = valor as { estado?: unknown; drivers?: unknown }
  if (v.estado === 'lido') return Array.isArray(v.drivers)
  return v.estado === 'so_windows' || v.estado === 'erro'
}
