// Tipos do Avançado com administrador (RN24b), iguais ao que o Rust devolve em
// src-tauri/src/otimizacoes/avancado/servico.rs e itens.rs. A tela só devolve o item, a ação e o id do plano.

export type ItemAvancado = 'telemetria' | 'hags' | 'vbs_hvci' | 'mitigacoes_cpu'
export type AcaoAvancado = 'aplicar' | 'desfazer'
export type RiscoAvancado = 'baixo' | 'medio' | 'alto'
export type QuandoVale = 'na_hora' | 'apos_reiniciar'

export type FaseAvancado = { tipo: 'ocioso' } | { tipo: 'aguardando_permissao'; item: ItemAvancado }

export interface ItemVisivelAvancado {
  item: ItemAvancado
  titulo: string
  descricao: string
  risco: RiscoAvancado
  vale: QuandoVale
  exige_confirmacao: boolean
  aviso: string | null
  /** Lido agora do registro, não do histórico */
  aplicado: boolean
  /** Política ou BIOS: sem botão de aplicar, com o motivo escrito */
  indisponivel: string | null
  erro_leitura: string | null
  reinicio_pendente: boolean
  registro_id: number | null
  aplicado_em: number | null
}

export interface Mito {
  titulo: string
  motivo: string
  selo: string
}

export interface ListaAvancado {
  disponivel: boolean
  motivo: string | null
  itens: ItemVisivelAvancado[]
  mitos: Mito[]
  fase: FaseAvancado
}

export interface PlanoVisivel {
  id: string
  item: ItemAvancado
  acao: AcaoAvancado
  titulo: string
  risco: RiscoAvancado
  vale: QuandoVale
  exige_confirmacao: boolean
  confirmado: boolean
  aviso: string | null
}

export type EstadoAcao = 'aplicado' | 'desfeito' | 'negado' | 'falhou'

export interface ResultadoAcao {
  item: ItemAvancado
  acao: AcaoAvancado
  estado: EstadoAcao
  vale_apos_reiniciar: boolean
  motivo: string | null
  registro_id: number | null
}

/** Item que a lista diz estar esperando o UAC (vem do backend, vale mesmo depois de reabrir a tela) */
export function itemAguardando(fase: FaseAvancado): ItemAvancado | null {
  return fase.tipo === 'aguardando_permissao' ? fase.item : null
}
