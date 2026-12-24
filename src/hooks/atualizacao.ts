import { createContext, useContext } from 'react'

// Atualização automática (RN29). Regras puras e tipos; o estado vive em ProvedorAtualizacao.

/** Checagem automática: ao abrir e a cada 6 h (RN29.2) */
export const INTERVALO_VERIFICACAO_MS = 6 * 60 * 60 * 1000
/** Sem resposta do GitHub neste prazo, a checagem vira erro de rede */
export const PRAZO_VERIFICACAO_MS = 15_000

export const TEXTO_SEM_SUPORTE = 'Atualização automática indisponível neste sistema'

export interface ConfigAtualizacao {
  automatica: boolean
  respondido: boolean
}

export type FaseAtualizacao =
  | { tipo: 'ocioso' }
  | { tipo: 'verificando' }
  | { tipo: 'atualizado' }
  | { tipo: 'disponivel'; versao: string; notas: string | null }
  | { tipo: 'baixando'; versao: string; baixado: number; total: number | null }
  | { tipo: 'pronto'; versao: string }

export interface Atualizacao {
  /** `null` até saber a plataforma; só o Windows atualiza sozinho nesta versão */
  suportado: boolean | null
  versaoAtual: string | null
  fase: FaseAtualizacao
  /** Texto de erro ou de espera (operação em andamento); `null` = nada a avisar */
  erro: string | null
  config: ConfigAtualizacao | null
  verificar: () => Promise<void>
  instalar: () => Promise<void>
  reiniciar: () => Promise<void>
  /** Devolve o texto da recusa ou `null` quando deu certo */
  definirAutomatica: (valor: boolean) => Promise<string | null>
}

const semAcao = async () => undefined

export const ContextoAtualizacao = createContext<Atualizacao>({
  suportado: null,
  versaoAtual: null,
  fase: { tipo: 'ocioso' },
  erro: null,
  config: null,
  verificar: semAcao,
  instalar: semAcao,
  reiniciar: semAcao,
  definirAutomatica: async () => 'A escolha só pode ser guardada dentro do aplicativo.',
})

export function useAtualizacao(): Atualizacao {
  return useContext(ContextoAtualizacao)
}

/** "v1.2.3" ou "1.2.3" (com sufixo "-beta" opcional); qualquer outra coisa é inválida */
function lerVersao(texto: unknown): { numeros: [number, number, number]; previa: boolean } | null {
  if (typeof texto !== 'string') return null
  const m = /^v?(\d+)\.(\d+)\.(\d+)(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$/.exec(texto.trim())
  if (!m) return null
  return { numeros: [Number(m[1]), Number(m[2]), Number(m[3])], previa: m[4] !== undefined }
}

/** -1, 0 ou 1; `null` se alguma das duas não for uma versão válida. Pré-lançamento vale menos que a final */
export function compararVersoes(a: unknown, b: unknown): -1 | 0 | 1 | null {
  const va = lerVersao(a)
  const vb = lerVersao(b)
  if (!va || !vb) return null
  for (const [i, x] of va.numeros.entries()) {
    const y = vb.numeros[i] ?? 0
    if (x !== y) return x < y ? -1 : 1
  }
  if (va.previa === vb.previa) return 0
  return va.previa ? -1 : 1
}

/** Só uma versão estritamente maior vale; versão inválida nunca vira "atualização" */
export function haVersaoNova(atual: unknown, candidata: unknown): boolean {
  return compararVersoes(atual, candidata) === -1
}

export type EventoDownload =
  | { event: 'Started'; data: { contentLength?: number } }
  | { event: 'Progress'; data: { chunkLength: number } }
  | { event: 'Finished' }

export interface ProgressoDownload {
  baixado: number
  total: number | null
}

export function aplicarEvento(progresso: ProgressoDownload, evento: EventoDownload): ProgressoDownload {
  if (evento.event === 'Started') {
    const total = evento.data.contentLength
    return { baixado: 0, total: typeof total === 'number' && total > 0 ? total : null }
  }
  if (evento.event === 'Progress') return { ...progresso, baixado: progresso.baixado + evento.data.chunkLength }
  return progresso.total === null ? progresso : { ...progresso, baixado: progresso.total }
}

/** 0 a 100, inteiro; `null` sem tamanho total conhecido */
export function porcentagem(baixado: number, total: number | null): number | null {
  if (total === null || !(total > 0)) return null
  return Math.min(100, Math.max(0, Math.floor((baixado / total) * 100)))
}

/** Erro do plugin ou da rede em português claro (RN29.5); nunca devolve o texto cru em inglês */
export function textoErro(erro: unknown): string {
  const bruto = (typeof erro === 'string' ? erro : erro instanceof Error ? erro.message : '').toLowerCase()
  if (/signature|minisign|pubkey|public key/.test(bruto)) {
    return 'A assinatura da atualização não confere. Nada foi instalado.'
  }
  if (/timed out|timeout|tempo/.test(bruto)) {
    return 'O GitHub não respondeu a tempo. Verifique a conexão e tente de novo.'
  }
  if (/error sending request|network|connect|dns|offline|fetch|unreachable/.test(bruto)) {
    return 'Sem conexão com o GitHub. Verifique a internet e tente de novo.'
  }
  return 'Não foi possível concluir a atualização. Tente de novo mais tarde.'
}
