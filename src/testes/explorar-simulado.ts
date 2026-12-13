// Dados fictícios e eventos simulados do Explorar disco, para os testes de tela e do provedor
import { act } from '@testing-library/react'
import type { InvokeArgs } from '@tauri-apps/api/core'
import type { EventCallback, UnlistenFn } from '@tauri-apps/api/event'
import { responderComando } from './respostas-tauri'
import type { Atalho, Entrada, FimVarredura, Nivel, Progresso, Recente } from '../hooks/explorar'

const GB = 1024 ** 3

export const ATALHOS: Atalho[] = [
  { nome: 'Início', caminho: '/casa/demo' },
  { nome: 'Downloads', caminho: '/casa/demo/Downloads' },
]

export const RECENTES: Recente[] = [{ caminho: '/casa/demo/Projetos', quando: 1_700_000_000, bytes: 3 * GB }]

const entrada = (parcial: Partial<Entrada> & Pick<Entrada, 'nome'>): Entrada => ({
  id: null,
  tipo: 'pasta',
  bytes: 0,
  itens: 0,
  situacao: 'completa',
  percentual: 0,
  modificado: null,
  ...parcial,
})

export const NIVEL_RAIZ: Nivel = {
  id: 0,
  nome: 'demo',
  caminho: '/casa/demo',
  trilha: [
    { id: null, nome: 'Raiz' },
    { id: null, nome: 'casa' },
    { id: 0, nome: 'demo' },
  ],
  pai: null,
  bytes: 130 * GB,
  itens: 1500,
  completo: true,
  entradas: [
    entrada({ id: 1, nome: 'Jogos', bytes: 80 * GB, itens: 900, percentual: 62 }),
    entrada({ id: 2, nome: 'Videos', bytes: 40 * GB, itens: 300, percentual: 31 }),
    entrada({ nome: 'Nuvem-exemplo', situacao: 'nuvem' }),
    entrada({ nome: 'Protegida', situacao: 'sem_acesso' }),
    entrada({ id: 3, nome: 'Soltos', tipo: 'arquivos_soltos', bytes: 10 * GB, itens: 300, percentual: 7 }),
  ],
}

export const NIVEL_JOGOS: Nivel = {
  ...NIVEL_RAIZ,
  id: 1,
  nome: 'Jogos',
  caminho: '/casa/demo/Jogos',
  trilha: [...NIVEL_RAIZ.trilha, { id: 1, nome: 'Jogos' }],
  pai: 0,
  bytes: 80 * GB,
  entradas: [entrada({ id: 4, nome: 'Jogo-A', bytes: 80 * GB, itens: 900, percentual: 100 })],
}

export const FIM_CONCLUIDA: FimVarredura = {
  estado: 'concluida',
  segundos: 38,
  itens: 1500,
  bytes: 130 * GB,
  pode_continuar: false,
  mensagem: null,
}

export const FIM_CANCELADA: FimVarredura = { ...FIM_CONCLUIDA, estado: 'cancelada', segundos: 15, pode_continuar: true }

export const PROGRESSO: Progresso = {
  itens: 4200,
  bytes: 12 * GB,
  ignoradas: 2,
  segundos: 14,
  atual: '/casa/demo/Jogos/Jogo-A',
  percentual: 41,
  disco_usado_bytes: 480 * GB,
  itens_por_segundo: 300,
  maiores: [{ nome: 'Jogos', bytes: 9 * GB, situacao: 'lendo' }],
}

/** Substitui `listen` do Tauri: guarda o ouvinte de cada evento para o teste disparar à mão */
export function criarEventos() {
  const ouvintes = new Map<string, (evento: { payload: unknown }) => void>()

  async function listenSimulado<T>(nome: string, aoReceber: EventCallback<T>): Promise<UnlistenFn> {
    // O teste emite o payload já no formato do evento; o cast só acompanha o tipo genérico do listen
    ouvintes.set(nome, ({ payload }) => aoReceber({ event: nome, id: 0, payload: payload as T }))
    return () => {
      ouvintes.delete(nome)
    }
  }

  const emitir = (nome: string, payload: unknown) =>
    act(async () => {
      ouvintes.get(nome)?.({ payload })
    })

  return { listenSimulado, emitir }
}

type Resposta = unknown | ((args?: InvokeArgs) => unknown)

/** Responde aos commands do Explorar disco (e aos da coleta); uma função na troca roda a cada chamada e pode rejeitar */
export function responderExplorar(trocas: Record<string, Resposta> = {}) {
  const base = responderComando({
    get_atalhos_explorar: ATALHOS,
    get_recentes_explorar: RECENTES,
    iniciar_varredura: undefined,
    continuar_varredura: undefined,
    cancelar_varredura: undefined,
    mostrar_no_explorador: undefined,
    abrir_ajustes_privacidade: undefined,
  })
  return async (comando: string, args?: InvokeArgs): Promise<unknown> => {
    const troca = trocas[comando]
    if (typeof troca === 'function') return troca(args)
    if (comando in trocas) return troca
    return base(comando)
  }
}
