// Tipos da Limpeza (espelham src-tauri/src/limpeza/*.rs; campos e enums em snake_case) e regras puras

export type Categoria =
  | 'temporarios_usuario'
  | 'cache_navegador'
  | 'relatorios_falha'
  | 'cache_por_app'
  | 'logs'
  | 'miniaturas'
  | 'instaladores'
  | 'documentos_antigos'
  | 'lixeira_sistema'

export type Confianca = 'alta' | 'media'

export interface ItemPlano {
  id: number
  caminho: string
  nome: string
  tipo: 'arquivo' | 'pasta'
  bytes: number
  categoria: Categoria
  motivo: string
  confianca: Confianca
  pre_marcado: boolean
}

export interface Plano {
  gerado_em: number
  itens: ItemPlano[]
  bytes_alta: number
  bytes_total: number
}

export interface ItemPulado {
  id: number
  caminho: string
  motivo: string
}

export interface ResultadoLimpeza {
  limpeza_id: number
  quantidade: number
  bytes: number
  pulados: ItemPulado[]
  resumo: string
}

/** Evento `limpeza-progresso` (espelha `ProgressoLimpeza` em execucao.rs) */
export interface ProgressoLimpeza {
  feitos: number
  total: number
  bytes: number
}

export function progressoLimpezaValido(valor: unknown): valor is ProgressoLimpeza {
  if (typeof valor !== 'object' || valor === null) return false
  const v = valor as Record<string, unknown>
  const inteiro = (n: unknown): n is number => typeof n === 'number' && Number.isInteger(n) && n >= 0
  return inteiro(v.feitos) && inteiro(v.total) && inteiro(v.bytes) && v.total > 0 && v.feitos <= v.total
}

export interface ResultadoDesfazer {
  limpeza_id: number
  restaurados: number
  bytes: number
  avisos: { caminho: string; motivo: string }[]
  indisponiveis: number
  resumo: string
}

export type EstadoItem = 'pendente' | 'na_lixeira' | 'pulado' | 'restaurado' | 'indisponivel' | 'apagado_de_vez'

export interface ItemRegistro {
  id: number
  caminho: string
  tipo: 'arquivo' | 'pasta'
  bytes: number
  modificado_em: number
  categoria: Categoria
  estado: EstadoItem
  motivo: string | null
}

export interface RegistroLimpeza {
  id: number
  /** Segundos desde 1970 */
  criada_em: number
  tipo: 'limpeza' | 'apagar_de_vez'
  estado: 'em_andamento' | 'concluida' | 'desfeita'
  itens: ItemRegistro[]
  bytes_na_lixeira: number
  pode_desfazer: boolean
}

export interface ConfigAutomatica {
  ativa: boolean
  modo: 'so_aviso'
  limite_mb: number
}

export interface AgoraLocal {
  dia_semana: number
  hora: number
  minuto: number
  data: number
}

// Mesmos limites do backend (automatica.rs), que é quem valida de verdade
// PREMISSA: limite editável de 100 a 100.000 MB, como no backend. Confirmar com: dono
export const LIMITE_MINIMO_MB = 100
export const LIMITE_MAXIMO_MB = 100_000
export const LIMITE_PADRAO_MB = 1_000

/** Ordem e título das categorias na tela: confiança alta primeiro, lixeira por último */
export const CATEGORIAS: { id: Categoria; titulo: string }[] = [
  { id: 'temporarios_usuario', titulo: 'Temporários do usuário' },
  { id: 'cache_navegador', titulo: 'Cache dos navegadores' },
  { id: 'relatorios_falha', titulo: 'Relatórios de falha' },
  { id: 'cache_por_app', titulo: 'Cache por app' },
  { id: 'logs', titulo: 'Logs antigos' },
  { id: 'miniaturas', titulo: 'Miniaturas' },
  { id: 'instaladores', titulo: 'Instaladores em Downloads' },
  { id: 'documentos_antigos', titulo: 'Documentos em Downloads' },
  { id: 'lixeira_sistema', titulo: 'Lixeira do sistema' },
]

export interface GrupoCategoria {
  id: Categoria
  titulo: string
  itens: ItemPlano[]
  bytes: number
  confianca: Confianca
  /** Motivo do primeiro item: igual para a categoria inteira */
  descricao: string
}

/** Agrupa o plano por categoria, na ordem da tela; categoria sem itens não aparece */
export function agruparPlano(plano: Plano): GrupoCategoria[] {
  return CATEGORIAS.flatMap(({ id, titulo }) => {
    const itens = plano.itens.filter(i => i.categoria === id)
    const [primeiro] = itens
    if (!primeiro) return []
    const bytes = itens.reduce((soma, i) => soma + i.bytes, 0)
    return [{ id, titulo, itens, bytes, confianca: primeiro.confianca, descricao: primeiro.motivo }]
  })
}

/** Só a lixeira do sistema nunca entra em "Mover para a lixeira" (RN23b.1) */
export function podeMover(item: Pick<ItemPlano, 'categoria'>): boolean {
  return item.categoria !== 'lixeira_sistema'
}

/** Ids que já vêm marcados: só os pré-marcados pelo backend (confiança alta) */
export function marcadosIniciais(plano: Plano): Set<number> {
  return new Set(plano.itens.filter(i => i.pre_marcado && podeMover(i)).map(i => i.id))
}

/** MB decimais (1 MB = 1.000.000 bytes), como o backend: "2.203,4 MB" */
export function formatarMb(bytes: number): string {
  if (bytes > 0 && bytes < 50_000) return '< 0,1 MB'
  const mb = bytes / 1_000_000
  return `${mb.toLocaleString('pt-BR', { maximumFractionDigits: 1 })} MB`
}

export function formatarItens(quantidade: number): string {
  return `${quantidade.toLocaleString('pt-BR')} ${quantidade === 1 ? 'item' : 'itens'}`
}

/** A interface é quem tem o fuso: o backend só compara dia, hora e minuto recebidos */
export function agoraLocal(agora: Date): AgoraLocal {
  return {
    dia_semana: agora.getDay(),
    hora: agora.getHours(),
    minuto: agora.getMinutes(),
    data: agora.getFullYear() * 10_000 + (agora.getMonth() + 1) * 100 + agora.getDate(),
  }
}

/** Valor do campo do limite: inteiro dentro da faixa, senão null */
export function lerLimiteMb(texto: string): number | null {
  if (!/^\d+$/.test(texto.trim())) return null
  const valor = Number(texto)
  return valor >= LIMITE_MINIMO_MB && valor <= LIMITE_MAXIMO_MB ? valor : null
}

export function formatarData(segundos: number): string {
  return new Date(segundos * 1000).toLocaleString('pt-BR', {
    day: '2-digit',
    month: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  })
}
