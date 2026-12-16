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

/** O endereço só é mostrado se for HTTPS; o endereço vem de uma lista fixa do Rust, mas a tela confere de novo */
export function linkSeguro(link: LinkOficial | null): LinkOficial | null {
  return link && link.url.startsWith('https://') ? link : null
}

/** Os mesmos endereços da permissão `opener:allow-open-url` em src-tauri/capabilities/default.json (D-058) */
export const HOSTS_OFICIAIS: readonly string[] = ['www.nvidia.com', 'www.amd.com', 'www.intel.com', 'www.realtek.com']

/** Só abre HTTPS, sem usuário, senha ou porta, em um dos domínios da lista fechada. URL inválida não abre */
export function podeAbrirNoNavegador(url: string): boolean {
  try {
    const u = new URL(url)
    return u.protocol === 'https:' && u.username === '' && u.password === '' && u.port === '' && HOSTS_OFICIAIS.includes(u.hostname)
  } catch {
    return false
  }
}

const CATEGORIAS: readonly unknown[] = ['video', 'rede', 'audio', 'outro']

function textoOuNulo(v: unknown): boolean {
  return v === null || typeof v === 'string'
}

function linkValido(v: unknown): boolean {
  if (v === null) return true
  if (typeof v !== 'object' || v === undefined) return false
  const l = v as Record<string, unknown>
  return typeof l.rotulo === 'string' && typeof l.dominio === 'string' && typeof l.url === 'string'
}

function driverValido(valor: unknown): boolean {
  if (typeof valor !== 'object' || valor === null) return false
  const d = valor as Record<string, unknown>
  return (
    typeof d.nome === 'string' &&
    textoOuNulo(d.fabricante) &&
    typeof d.versao === 'string' &&
    typeof d.data === 'string' &&
    (d.assinado === null || typeof d.assinado === 'boolean') &&
    CATEGORIAS.includes(d.categoria) &&
    linkValido(d.link)
  )
}

export function resultadoValido(valor: unknown): valor is ResultadoDrivers {
  if (typeof valor !== 'object' || valor === null) return false
  const v = valor as { estado?: unknown; drivers?: unknown }
  if (v.estado === 'lido') return Array.isArray(v.drivers) && v.drivers.every(driverValido)
  return v.estado === 'so_windows' || v.estado === 'erro'
}
