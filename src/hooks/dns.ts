// Tipos do DNS (RN24c.2), iguais ao que o Rust devolve em src-tauri/src/dns/servico.rs.
// A tela só devolve o id do adaptador (o GUID da própria lista) e um servidor da lista fechada.

export type ServidorDns = 'automatico' | 'cloudflare' | 'google'

export type EstadoAdaptador =
  | { tipo: 'livre' }
  | { tipo: 'aguardando_permissao'; acao: 'aplicar' | 'desfazer'; servidor: string | null }
  | { tipo: 'contando'; servidor: string; restante_s: number; lido_confirma: boolean; volta_para: string }
  | { tipo: 'mantido'; anterior: string }
  | { tipo: 'voltou_sozinho'; motivo: 'tempo' | 'voltar_agora' | 'reaberto'; anterior: string }
  | { tipo: 'pendente'; anterior: string }
  | { tipo: 'negado'; atual: string }
  | { tipo: 'nao_confirmou'; esperado: string; lido: string; termo: string }
  | { tipo: 'falhou'; motivo: string }
  | { tipo: 'desfeito'; anterior: string }

export interface AdaptadorDns {
  id: string
  nome: string
  descricao: string
  /** `null` = valor não lido ou que o app não guarda; veja `bloqueio` */
  atual: { rotulo: string; servidor: ServidorDns | null } | null
  bloqueio: string | null
  estado: EstadoAdaptador
}

export interface ServidorVisivelDns {
  servidor: ServidorDns
  nome: string
  enderecos: string[]
}

export interface ListaDns {
  disponivel: boolean
  motivo: string | null
  erro: { motivo: string; termo: string } | null
  servidores: ServidorVisivelDns[]
  adaptadores: AdaptadorDns[]
  pendentes: number
  em_andamento: string | null
  segundos_contagem: number
}

export function listaDnsValida(v: unknown): v is ListaDns {
  if (typeof v !== 'object' || v === null) return false
  const l = v as Record<string, unknown>
  return typeof l.disponivel === 'boolean' && Array.isArray(l.servidores) && Array.isArray(l.adaptadores) && typeof l.pendentes === 'number'
}

/** Estados em que o backend ainda trabalha: a tela relê de tempos em tempos */
export function emAndamento(a: AdaptadorDns): boolean {
  return a.estado.tipo === 'aguardando_permissao' || a.estado.tipo === 'contando'
}
