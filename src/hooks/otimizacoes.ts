// Tipos dos commands de Otimizações e Liberar RAM (src-tauri/src/otimizacoes/) e regras puras da tela.
// Os nomes de campo seguem o JSON do Rust (snake_case); só os argumentos dos commands vão em camelCase.

export type AjusteId =
  | 'game_dvr'
  | 'transparencia'
  | 'id_publicidade'
  | 'experiencias_personalizadas'
  | 'dicas'
  | 'animacoes_dock'
  | 'animacoes_janelas'

export type CategoriaAjuste = 'desempenho' | 'privacidade_conforto'

export interface ItemAjuste {
  ajuste: AjusteId
  titulo: string
  descricao: string
  categoria: CategoriaAjuste
  risco: 'baixo'
  fonte_ganho: 'medido' | 'sem_prova'
  exige_admin: boolean
  aplicado: boolean
  erro_leitura: string | null
  registro_id: number | null
  aplicado_em: number | null
}

export type PerfilId = 'jogo' | 'dia_a_dia' | 'privacidade'

export type ItemPerfil = { tipo: 'ajuste'; ajuste: AjusteId } | { tipo: 'inicializacao' }

export interface Perfil {
  id: PerfilId
  titulo: string
  descricao: string
  itens: ItemPerfil[]
  vazio: boolean
}

export interface ResultadoAjuste {
  ajuste: AjusteId
  estado: 'aplicado' | 'ja_aplicado'
  registro_id: number | null
}

export interface AppInicio {
  id: string
  nome: string
  comando: string
  origem: string
  ativo: boolean
}

export interface ListaInicializacao {
  apps: AppInicio[]
  ativos: number
}

export interface Mudanca {
  id: string
  ligar: boolean
}

export type EstadoMudanca = 'aplicado' | 'ja_no_estado' | 'falhou'

export interface ItemMudanca {
  id: string
  nome: string
  ligar: boolean
  estado: EstadoMudanca
  registro_id: number | null
  motivo: string | null
}

export interface ResultadoInicializacao {
  lote_id: number
  itens: ItemMudanca[]
  antes: number
  depois: number | null
}

export type EstadoItemPerfil = 'aplicado' | 'ja_aplicado' | 'falhou' | 'sem_apps'

export interface ResultadoItemPerfil {
  item: ItemPerfil
  estado: EstadoItemPerfil
  motivo: string | null
  registro_id: number | null
}

export interface ResultadoPerfil {
  lote_id: number
  itens: ResultadoItemPerfil[]
  inicializacao: ResultadoInicializacao | null
}

export interface FalhaDesfazer {
  alvo: string
  motivo: string
}

export interface ResultadoDesfazer {
  desfeitos: number
  falhas: FalhaDesfazer[]
  apps_ativos: number | null
}

export type EstadoRegistro = 'pendente' | 'aplicado' | 'falhou' | 'desfeito'

export interface RegistroOtimizacao {
  id: number
  lote_id: number | null
  criado_em: number
  tipo: 'ajuste' | 'inicializacao'
  alvo: string
  estado: EstadoRegistro
}

export interface LoteOtimizacao {
  id: number
  criado_em: number
  origem: string
  apps_antes: number | null
  apps_depois: number | null
  itens: RegistroOtimizacao[]
  pode_desfazer: boolean
}

// ---- Liberar RAM ----

export type Protecao = 'sistema' | 'antivirus' | 'anticheat' | 'proprio_app'

export interface GrupoProcesso {
  nome: string
  nome_exibicao: string
  exe: string | null
  pids: number[]
  processos: number
  bytes: number
  protegido: Protecao | null
}

export interface ListaRam {
  gerado_em: number
  livre_bytes: number
  total_bytes: number
  elegiveis: number
  grupos: GrupoProcesso[]
}

export type FaseRam =
  | { fase: 'ocioso' }
  | { fase: 'fechando'; enviados: number; total: number }
  | { fase: 'esperando'; restantes_s: number }
  | { fase: 'medindo' }

export type ResultadoProcesso = 'fechado' | 'acesso_negado' | 'ja_encerrado' | 'protegido' | 'falhou'

export interface ItemResultadoRam {
  item_id: number | null
  pid: number
  nome: string
  nome_exibicao: string
  exe: string | null
  bytes: number
  resultado: ResultadoProcesso
  motivo: string | null
  reabrir_id: number | null
}

export interface ResultadoFechamento {
  fechamento_id: number
  livre_antes: number
  livre_depois: number | null
  fechados: number
  itens: ItemResultadoRam[]
}

export interface ItemFechado {
  id: number
  pid: number
  nome: string
  exe: string | null
  bytes: number
  resultado: ResultadoProcesso
  motivo: string | null
  reaberto: boolean
}

export interface Fechamento {
  id: number
  criado_em: number
  livre_antes: number
  livre_depois: number | null
  itens: ItemFechado[]
}

export interface Consumidor {
  nome_exibicao: string
  bytes: number
}

export interface DiagnosticoMemoria {
  total_bytes: number
  em_uso_bytes: number
  livre_bytes: number
  cache_bytes: number | null
  maiores: Consumidor[]
}

// ---- Regras puras ----

/** O backend devolve erro como texto; qualquer outra coisa vira a mensagem genérica */
export function mensagemDe(erro: unknown): string {
  return typeof erro === 'string' && erro ? erro : 'Não foi possível concluir. Tente de novo.'
}

/** MB inteiros, como a lista de programas ("2.140 MB") */
export function formatarMb(bytes: number): string {
  return `${Math.round(bytes / 1_000_000).toLocaleString('pt-BR')} MB`
}

/** GB com uma casa a partir de 1 GB; abaixo disso, MB inteiros ("4,8 GB", "620 MB") */
export function formatarMemoria(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 })} GB`
  return `${Math.round(bytes / 1_000_000).toLocaleString('pt-BR')} MB`
}

/** Diferença assinada na mesma unidade da leitura: "+1,3 GB" ou "-200 MB" */
export function formatarDiferenca(antes: number, depois: number): string {
  const d = depois - antes
  return `${d < 0 ? '-' : '+'}${formatarMemoria(Math.abs(d))}`
}

export function formatarQuando(segundos: number): string {
  return new Date(segundos * 1000).toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })
}

/** "há 2 dias" a partir de segundos Unix; relógio adiantado vira "agora" */
export function tempoRelativo(segundos: number, agoraSegundos: number): string {
  const s = Math.max(0, agoraSegundos - segundos)
  if (s < 60) return 'agora'
  if (s < 3600) return `há ${Math.floor(s / 60)} min`
  if (s < 86_400) return `há ${Math.floor(s / 3600)} h`
  const dias = Math.floor(s / 86_400)
  return `há ${dias} ${dias === 1 ? 'dia' : 'dias'}`
}

export function textoFonteGanho(fonte: ItemAjuste['fonte_ganho']): string {
  return fonte === 'medido' ? 'Ganho medido' : 'Sem prova de ganho'
}

export const TEXTO_PROTECAO: Record<Protecao, string> = {
  sistema: 'Protegido: sistema',
  antivirus: 'Protegido: antivírus',
  anticheat: 'Protegido: anticheat',
  proprio_app: 'Protegido: o próprio app',
}

/** Só as mudanças que diferem do estado atual: marcar e desmarcar de volta não vira mudança */
export function mudancasPendentes(apps: AppInicio[], marcas: ReadonlyMap<string, boolean>): Mudanca[] {
  return apps.flatMap(a => {
    const ligar = marcas.get(a.id)
    return ligar === undefined || ligar === a.ativo ? [] : [{ id: a.id, ligar }]
  })
}

/** Contagem prevista de apps ativos se as mudanças pendentes forem aplicadas */
export function ativosPrevistos(ativos: number, mudancas: Mudanca[]): number {
  return Math.max(0, ativos + mudancas.reduce((soma, m) => soma + (m.ligar ? 1 : -1), 0))
}

/**
 * Há algo para o "Desfazer o perfil"? Item que falhou ao devolver não tem registro_id, mas o
 * registro fica Pendente no lote (D-045): o Desfazer do lote precisa continuar à vista.
 */
export function podeDesfazerPerfil(r: ResultadoPerfil): boolean {
  const mexeu = (e: string) => e === 'aplicado' || e === 'falhou'
  return r.itens.some(i => mexeu(i.estado)) || (r.inicializacao?.itens.some(i => mexeu(i.estado)) ?? false)
}

export function perfilTeveFalha(r: ResultadoPerfil): boolean {
  return r.itens.some(i => i.estado === 'falhou') || (r.inicializacao?.itens.some(i => i.estado === 'falhou') ?? false)
}

export type EstadoPrograma = 'fechado' | 'parcial' | 'acesso_negado' | 'ja_encerrado' | 'protegido' | 'falhou'

export interface ProgramaResultado {
  chave: string
  nome: string
  processos: number
  fechados: number
  bytes: number
  estado: EstadoPrograma
  motivo: string | null
  reabrirId: number | null
}

/** Identidade de um grupo da lista: a mesma que o backend usa para agrupar (nome + exe + proteção) */
export function chaveGrupo(g: GrupoProcesso): string {
  return `${g.nome}|${g.exe ?? ''}|${g.protegido ?? ''}`
}

/** O backend devolve um item por processo; a tela mostra um por programa (12 do Chrome = 1 linha) */
export function agruparResultados(itens: ItemResultadoRam[]): ProgramaResultado[] {
  const mapa = new Map<string, ProgramaResultado>()
  for (const i of itens) {
    // Mesmo nome com exe diferente (duas instalações) são programas diferentes
    const chave = `${i.nome}|${i.exe ?? ''}`
    const atual = mapa.get(chave) ?? { chave, nome: i.nome_exibicao, processos: 0, fechados: 0, bytes: 0, estado: 'fechado' as EstadoPrograma, motivo: null, reabrirId: null }
    atual.processos += 1
    atual.bytes += i.bytes
    if (i.resultado === 'fechado') atual.fechados += 1
    else if (atual.motivo === null) atual.motivo = i.motivo
    atual.reabrirId = atual.reabrirId ?? i.reabrir_id
    if (i.resultado !== 'fechado') atual.estado = i.resultado
    mapa.set(chave, atual)
  }
  for (const p of mapa.values()) {
    if (p.fechados > 0 && p.fechados < p.processos) p.estado = 'parcial'
    else if (p.fechados === p.processos) p.estado = 'fechado'
  }
  return [...mapa.values()]
}
