import { createContext, useContext } from 'react'

// Formas devolvidas pelos commands do Rust (src-tauri/src/explorar/); nomes iguais aos de lá

export type Situacao = 'completa' | 'parcial' | 'nao_analisada' | 'nuvem' | 'sem_acesso'

export interface Entrada {
  id: number | null
  nome: string
  tipo: 'pasta' | 'arquivos_soltos'
  bytes: number
  itens: number
  situacao: Situacao
  percentual: number
  modificado: number | null
}

export interface ItemTrilha {
  id: number | null
  nome: string
}

export interface Nivel {
  id: number
  nome: string
  caminho: string
  trilha: ItemTrilha[]
  pai: number | null
  bytes: number
  itens: number
  completo: boolean
  entradas: Entrada[]
}

export interface MaiorParcial {
  nome: string
  bytes: number
  situacao: 'lendo' | 'concluida' | 'na_fila'
}

export interface Progresso {
  itens: number
  bytes: number
  ignoradas: number
  segundos: number
  atual: string
  percentual: number | null
  disco_usado_bytes: number | null
  itens_por_segundo: number
  maiores: MaiorParcial[]
}

export interface FimVarredura {
  estado: 'concluida' | 'cancelada' | 'falhou'
  segundos: number
  itens: number
  bytes: number
  pode_continuar: boolean
  mensagem: string | null
}

export interface ErroVarredura {
  tipo: 'sem_permissao' | 'nuvem' | 'inexistente' | 'leitura' | 'ocupado'
  mensagem: string
  caminho: string
}

export interface Atalho {
  nome: string
  caminho: string
}

export interface Recente {
  caminho: string
  quando: number
  bytes: number
}

export type Fase =
  | { tipo: 'inicio' }
  | { tipo: 'varrendo'; caminho: string; progresso: Progresso | null; retomada: boolean }
  | { tipo: 'resultado'; caminho: string; nivel: Nivel; fim: FimVarredura; percentual: number | null }
  | { tipo: 'erro'; erro: ErroVarredura }

export interface Explorar {
  fase: Fase
  atalhos: Atalho[]
  recentes: Recente[]
  // Recusa de uma ação avulsa (abrir no gerenciador, ajustes); null quando não há
  erroAcao: string | null
  escolherPasta: () => Promise<void>
  analisar: (caminho: string) => Promise<void>
  cancelar: () => void
  continuar: () => Promise<void>
  abrirPasta: (id: number) => Promise<void>
  voltarAoInicio: () => void
  mostrarNoExplorador: (id: number) => Promise<void>
  abrirAjustesPrivacidade: () => Promise<void>
}

const SEM_PROVEDOR = 'O Explorar disco só funciona dentro do aplicativo.'

export const ContextoExplorar = createContext<Explorar>({
  fase: { tipo: 'inicio' },
  atalhos: [],
  recentes: [],
  erroAcao: SEM_PROVEDOR,
  escolherPasta: async () => undefined,
  analisar: async () => undefined,
  cancelar: () => undefined,
  continuar: async () => undefined,
  abrirPasta: async () => undefined,
  voltarAoInicio: () => undefined,
  mostrarNoExplorador: async () => undefined,
  abrirAjustesPrivacidade: async () => undefined,
})

export function useExplorar(): Explorar {
  return useContext(ContextoExplorar)
}
