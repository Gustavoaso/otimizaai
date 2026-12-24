// Tipos do Modo mínimo de processos (RN24d), iguais ao que o Rust devolve em
// src-tauri/src/otimizacoes/modo_minimo/servico.rs e itens.rs (campos em snake_case, sem rename).
// A tela só devolve ids da lista fechada, o ajuste de juntar marcado ou não e o id do plano.

import type { AcaoAvancado } from './avancado'

export type ItemMinimo =
  | 'fax'
  | 'retail_demo'
  | 'diag_track'
  | 'localizacao'
  | 'mapas'
  | 'pca'
  | 'impressao'
  | 'busca'
  | 'bluetooth'
  | 'xbox'
  | 'tablet_input'
  | 'pre_carregamento'
  | 'compartilhamento'
  | 'descoberta_rede'

export type GrupoMinimo = 'seguro' | 'depende_do_uso'
export type EstadoItemMinimo = 'ativo' | 'parcial' | 'desligado' | 'indisponivel'
export type FaseModoMinimo = { tipo: 'ocioso' } | { tipo: 'aguardando_permissao' }

export interface ServicoVisivelMinimo {
  nome: string
  /** `Start` lido agora; `null` = o serviço não existe nesta edição do Windows */
  start: number | null
}

export interface ItemVisivelMinimo {
  item: ItemMinimo
  grupo: GrupoMinimo
  titulo: string
  descricao: string
  perde: string
  marcado_por_padrao: boolean
  estado: EstadoItemMinimo
  servicos: ServicoVisivelMinimo[]
  erro_leitura: string | null
  desfazivel: boolean
  reinicio_pendente: boolean
}

export interface AjusteJuntarVisivel {
  id: string
  titulo: string
  descricao: string
  perde: string
  marcado_por_padrao: boolean
  servicos_juntos: string[]
  desfazivel: boolean
  reinicio_pendente: boolean
}

export interface ListaModoMinimo {
  disponivel: boolean
  motivo: string | null
  itens: ItemVisivelMinimo[]
  /** `null` fora do Windows */
  juntar: AjusteJuntarVisivel | null
  ha_item_aplicado: boolean
  reinicio_pendente: boolean
  fase: FaseModoMinimo
}

export interface ItemDoPlanoMinimo {
  item: ItemMinimo
  titulo: string
  /** O que se perde (só no Aplicar) */
  perde: string | null
  servicos: string[]
  /** Serviços mexidos na hora: no Aplicar, os que rodam e serão parados; no Desfazer, os que rodavam e voltam a iniciar */
  mexe_agora: string[]
}

export interface JuntarDoPlano {
  titulo: string
  perde: string | null
  servicos: string[]
}

export interface PlanoModoMinimo {
  id: string
  acao: AcaoAvancado
  itens: ItemDoPlanoMinimo[]
  juntar: JuntarDoPlano | null
  /** O plano inclui o `svchost` juntado, que só vale após reiniciar */
  vale_apos_reiniciar: boolean
  confirmado: boolean
}

export type EstadoAcaoMinimo = 'aplicado' | 'desfeito' | 'parcial' | 'negado' | 'falhou'

/** O que a releitura do estado dos serviços confirmou, por item */
export type EfeitoAgoraMinimo = 'parado_agora' | 'ja_parado' | 'vale_apos_reiniciar' | 'reiniciado' | 'nao_reiniciado' | 'sem_inicio'

export interface ResultadoItemMinimo {
  item: ItemMinimo
  estado: EstadoAcaoMinimo
  efeito: EfeitoAgoraMinimo | null
  /** Este item só vale após reiniciar o Windows (algum serviço não parou) */
  vale_apos_reiniciar: boolean
  motivo: string | null
}

export interface ResultadoModoMinimo {
  acao: AcaoAvancado
  estado: EstadoAcaoMinimo
  itens: ResultadoItemMinimo[]
  juntar: EstadoAcaoMinimo | null
  vale_apos_reiniciar: boolean
  motivo: string | null
}

/** Id do ajuste de juntar no registro de otimizações (`ID_JUNTAR` em itens.rs) */
export const ID_JUNTAR = 'svchost_juntar'

/**
 * Nomes dos alvos que o histórico mostra (o histórico não lê o Modo mínimo). Iguais aos `titulo` de
 * itens.rs; o teste modoMinimo.test.ts acusa divergência
 */
export const TITULOS_MODO_MINIMO: Record<ItemMinimo | typeof ID_JUNTAR, string> = {
  fax: 'Fax',
  retail_demo: 'Demonstração de loja',
  diag_track: 'Telemetria (experiências conectadas)',
  localizacao: 'Localização',
  mapas: 'Mapas',
  pca: 'Assistente de compatibilidade de programas',
  impressao: 'Impressão',
  busca: 'Busca do Windows',
  bluetooth: 'Bluetooth',
  xbox: 'Xbox',
  tablet_input: 'Caneta e teclado de toque',
  pre_carregamento: 'Pré-carregamento de apps (SysMain)',
  compartilhamento: 'Compartilhamento de arquivos (SMB)',
  descoberta_rede: 'Descoberta de rede',
  svchost_juntar: 'Juntar serviços no mesmo processo',
}

export function tituloAlvoModoMinimo(alvo: string): string {
  const titulos: Record<string, string | undefined> = TITULOS_MODO_MINIMO
  return titulos[alvo] ?? alvo
}

export const TEXTO_ESTADO_ITEM: Record<EstadoItemMinimo, string> = {
  ativo: 'Ativo',
  parcial: 'Parte desligada',
  desligado: 'Desligado',
  indisponivel: 'Indisponível',
}

/** Só item com algo a desligar e lido sem erro pode ser marcado (o resto o backend recusaria ou pularia) */
export function podeMarcar(i: ItemVisivelMinimo): boolean {
  return i.erro_leitura === null && (i.estado === 'ativo' || i.estado === 'parcial')
}

/** Padrão da RN24d.1: o grupo Seguro marcado, o resto desmarcado */
export function marcadosPorPadrao(lista: ListaModoMinimo): ItemMinimo[] {
  return lista.itens.filter(i => i.marcado_por_padrao && podeMarcar(i)).map(i => i.item)
}

/** Itens marcados na ordem da lista (a mesma ordem canônica do backend) */
export function itensParaPlanejar(lista: ListaModoMinimo, marcados: ItemMinimo[]): ItemMinimo[] {
  return lista.itens.filter(i => marcados.includes(i.item) && podeMarcar(i)).map(i => i.item)
}
