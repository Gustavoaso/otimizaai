import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, render, screen, within, fireEvent, waitFor } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import type { ReactNode } from 'react'
import { ExplorarDisco } from './ExplorarDisco'
import { ProvedorExplorar } from '../../hooks/ProvedorExplorar'
import { ProvedorMetricas } from '../../hooks/ProvedorMetricas'
import {
  FIM_CANCELADA,
  FIM_CONCLUIDA,
  NIVEL_JOGOS,
  NIVEL_RAIZ,
  PROGRESSO,
  criarEventos,
  responderExplorar,
} from '../../testes/explorar-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([comando]) => comando === nome)

const ultima = (nome: string) => chamadas(nome)[chamadas(nome).length - 1]

function Provedores({ children }: { children: ReactNode }) {
  return (
    <ProvedorMetricas>
      <ProvedorExplorar>{children}</ProvedorExplorar>
    </ProvedorMetricas>
  )
}

describe('ExplorarDisco', () => {
  let eventos: ReturnType<typeof criarEventos>

  const abrir = () => render(<ExplorarDisco />, { wrapper: Provedores })
  const botao = (nome: string | RegExp) => screen.getByRole('button', { name: nome })

  // Leva a tela até o resultado da pasta de exemplo
  async function ate(fim = FIM_CONCLUIDA) {
    abrir()
    fireEvent.click(await screen.findByRole('button', { name: 'Analisar Início' }))
    await screen.findByText('Varrendo…')
    await eventos.emitir('explorar-fim', fim)
  }

  beforeEach(() => {
    eventos = criarEventos()
    vi.mocked(listen).mockImplementation(eventos.listenSimulado)
    invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_RAIZ }))
  })

  afterEach(() => {
    cleanup()
    vi.clearAllMocks()
  })

  describe('início', () => {
    it('mostra atalhos, discos e varreduras recentes', async () => {
      abrir()
      expect(await screen.findByRole('button', { name: 'Analisar Downloads' })).toBeInTheDocument()
      expect(screen.getByRole('button', { name: 'Escolher pasta' })).toBeInTheDocument()
      expect(await screen.findByRole('button', { name: 'Analisar de novo /casa/demo/Projetos' })).toBeInTheDocument()
      expect(screen.getByText('Só leitura')).toBeInTheDocument()
    })

    it('um atalho inicia a varredura daquela pasta', async () => {
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Analisar Downloads' }))
      expect(await screen.findByText('Varrendo…')).toBeInTheDocument()
      expect(chamadas('iniciar_varredura')[0]?.[1]).toEqual({ caminho: '/casa/demo/Downloads' })
    })

    it('uma varredura recente é repetida pelo mesmo caminho', async () => {
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Analisar de novo /casa/demo/Projetos' }))
      await screen.findByText('Varrendo…')
      expect(chamadas('iniciar_varredura')[0]?.[1]).toEqual({ caminho: '/casa/demo/Projetos' })
    })

    it('Escolher pasta abre o seletor do sistema e varre a escolhida', async () => {
      vi.mocked(open).mockResolvedValueOnce('/casa/demo/Outra')
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Escolher pasta' }))
      await screen.findByText('Varrendo…')
      expect(chamadas('iniciar_varredura')[0]?.[1]).toEqual({ caminho: '/casa/demo/Outra' })
    })
  })

  describe('varrendo', () => {
    it('mostra o progresso (com texto, não só barra) e o botão Cancelar', async () => {
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Analisar Início' }))
      await screen.findByText('Varrendo…')
      await eventos.emitir('explorar-progresso', PROGRESSO)
      expect(screen.getByRole('progressbar', { name: 'Progresso da varredura' })).toHaveAttribute('aria-valuenow', '41')
      expect(screen.getByText('41%')).toBeInTheDocument()
      expect(screen.getByLabelText('Tempo decorrido')).toHaveTextContent('00:14')
      expect(screen.getByText('Lendo…')).toBeInTheDocument()

      fireEvent.click(botao('Cancelar'))
      expect(chamadas('cancelar_varredura')).toHaveLength(1)
    })

    it('sem estimativa de percentual diz isso em texto', async () => {
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Analisar Início' }))
      await screen.findByText('Varrendo…')
      await eventos.emitir('explorar-progresso', { ...PROGRESSO, percentual: null, disco_usado_bytes: null })
      expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuetext', 'Sem estimativa')
      expect(screen.getByText(/Sem estimativa de percentual/)).toBeInTheDocument()
    })
  })

  describe('resultado concluído', () => {
    it('mostra o resumo, a trilha e a lista com o que não foi lido sinalizado em texto', async () => {
      await ate()
      expect(screen.getByText('Varredura concluída em 38 s · 130,0 GB em 1.500 itens')).toBeInTheDocument()
      const trilha = screen.getByRole('navigation', { name: 'Caminho' })
      expect(within(trilha).getByText('demo')).toHaveAttribute('aria-current', 'page')

      const lista = screen.getByRole('table', { name: 'Pastas por tamanho' })
      expect(within(lista).getByRole('button', { name: 'Abrir Jogos' })).toBeInTheDocument()
      expect(within(lista).getByText('Nuvem · não analisada')).toBeInTheDocument()
      expect(within(lista).getByText('Sem acesso')).toBeInTheDocument()
      // Soltos é só arquivos: não abre
      expect(within(lista).queryByRole('button', { name: 'Abrir Soltos' })).toBeNull()
    })

    it('modo Dividido mostra lista e mapa; Lista e Mapa mostram só um', async () => {
      await ate()
      expect(screen.getByRole('tab', { name: 'Dividido' })).toHaveAttribute('aria-selected', 'true')
      expect(screen.getByRole('table', { name: 'Pastas por tamanho' })).toBeInTheDocument()
      expect(screen.getByRole('group', { name: 'Mapa de tamanhos da pasta' })).toBeInTheDocument()

      fireEvent.click(screen.getByRole('tab', { name: 'Lista' }))
      expect(screen.queryByRole('group', { name: 'Mapa de tamanhos da pasta' })).toBeNull()
      expect(screen.getByRole('table', { name: 'Pastas por tamanho' })).toBeInTheDocument()

      fireEvent.click(screen.getByRole('tab', { name: 'Mapa' }))
      expect(screen.queryByRole('table', { name: 'Pastas por tamanho' })).toBeNull()
      const mapa = screen.getByRole('group', { name: 'Mapa de tamanhos da pasta' })
      expect(within(mapa).getByRole('button', { name: /^Jogos, 80,0 GB, 62%/ })).toBeInTheDocument()
      expect(within(mapa).getByRole('img', { name: 'Protegida: sem acesso' })).toBeInTheDocument()
    })

    it('entrar numa pasta (lista ou mapa) pede o nível e a trilha leva de volta', async () => {
      await ate()
      invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_JOGOS }))
      fireEvent.click(screen.getByRole('button', { name: 'Abrir Jogos' }))
      await waitFor(() => expect(ultima('explorar_nivel')?.[1]).toEqual({ id: 1 }))
      const trilha = screen.getByRole('navigation', { name: 'Caminho' })
      expect(await within(trilha).findByText('Jogos')).toHaveAttribute('aria-current', 'page')

      invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_RAIZ }))
      fireEvent.click(within(trilha).getByRole('button', { name: 'demo' }))
      await waitFor(() => expect(ultima('explorar_nivel')?.[1]).toEqual({ id: 0 }))
    })

    it('Subir um nível só vale fora da raiz', async () => {
      await ate()
      expect(botao('Subir um nível')).toBeDisabled()

      invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_JOGOS }))
      fireEvent.click(screen.getByRole('button', { name: 'Abrir Jogos' }))
      await waitFor(() => expect(botao('Subir um nível')).toBeEnabled())

      invokeMock.mockImplementation(responderExplorar({ explorar_nivel: NIVEL_RAIZ }))
      fireEvent.click(botao('Subir um nível'))
      await waitFor(() => expect(ultima('explorar_nivel')?.[1]).toEqual({ id: 0 }))
    })

    it('Mostrar no Explorador usa o nível aberto; Nova varredura volta ao início', async () => {
      await ate()
      fireEvent.click(botao('Mostrar no Explorador'))
      await waitFor(() => expect(chamadas('mostrar_no_explorador')[0]?.[1]).toEqual({ id: 0 }))

      fireEvent.click(botao('Nova varredura'))
      expect(screen.getByText('Escolha uma pasta para analisar')).toBeInTheDocument()
    })

    it('mostra a recusa quando o sistema não consegue mostrar a pasta', async () => {
      await ate()
      invokeMock.mockImplementation(responderExplorar({ mostrar_no_explorador: () => Promise.reject('A pasta não existe mais.') }))
      fireEvent.click(botao('Mostrar no Explorador'))
      expect(await screen.findByRole('alert')).toHaveTextContent('A pasta não existe mais.')
    })

    it('pasta vazia explica e oferece sair', async () => {
      invokeMock.mockImplementation(
        responderExplorar({ explorar_nivel: { ...NIVEL_JOGOS, entradas: [], bytes: 0, itens: 0 } }),
      )
      await ate()
      expect(screen.getByRole('heading', { name: 'Esta pasta está vazia' })).toBeInTheDocument()
      expect(botao('Voltar para demo')).toBeInTheDocument()
      expect(botao('Escolher outra pasta')).toBeInTheDocument()
    })
  })

  describe('resultado cancelado', () => {
    it('avisa que os tamanhos são parciais, sem depender só de cor', async () => {
      await ate(FIM_CANCELADA)
      expect(screen.getByText('Varredura cancelada: os tamanhos abaixo são parciais.')).toBeInTheDocument()
      expect(screen.getByText(/resultado parcial/)).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: 'Mostrar no Explorador' })).toBeNull()
      fireEvent.click(screen.getByRole('tab', { name: 'Mapa' }))
      expect(screen.getByText('Mapa de tamanhos (parcial)')).toBeInTheDocument()
    })

    it('Continuar varredura retoma e volta a mostrar Varrendo', async () => {
      await ate(FIM_CANCELADA)
      fireEvent.click(botao('Continuar varredura'))
      expect(await screen.findByText('Varrendo…')).toBeInTheDocument()
      expect(chamadas('continuar_varredura')).toHaveLength(1)
    })

    it('Recomeçar varre a mesma pasta de novo e Continuar some se não for possível', async () => {
      await ate({ ...FIM_CANCELADA, pode_continuar: false })
      expect(screen.queryByRole('button', { name: 'Continuar varredura' })).toBeNull()
      fireEvent.click(botao('Recomeçar'))
      await screen.findByText('Varrendo…')
      expect(ultima('iniciar_varredura')?.[1]).toEqual({ caminho: '/casa/demo' })
    })
  })

  describe('erro', () => {
    const rejeitar = (tipo: string, mensagem: string) =>
      invokeMock.mockImplementation(
        responderExplorar({ iniciar_varredura: () => Promise.reject({ tipo, mensagem, caminho: '/casa/convidado' }) }),
      )

    async function analisarInicio() {
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Analisar Início' }))
    }

    it('sem permissão: explica, não oferece administrador e abre os ajustes de privacidade', async () => {
      rejeitar('sem_permissao', 'Sem permissão para ler esta pasta. Nada foi lido e nada foi alterado.')
      await analisarInicio()
      expect(await screen.findByRole('heading', { name: 'Sem permissão para ler esta pasta' })).toBeInTheDocument()
      expect(screen.getByText('Acesso negado')).toBeInTheDocument()
      expect(screen.getByText('/casa/convidado')).toBeInTheDocument()
      expect(screen.queryByText(/administrador$/i)).toBeNull()

      fireEvent.click(botao('Abrir ajustes de privacidade'))
      await waitFor(() => expect(chamadas('abrir_ajustes_privacidade')).toHaveLength(1))
    })

    it('Tentar de novo repete a varredura do mesmo caminho', async () => {
      rejeitar('sem_permissao', 'Sem permissão.')
      await analisarInicio()
      invokeMock.mockImplementation(responderExplorar())
      fireEvent.click(await screen.findByRole('button', { name: 'Tentar de novo' }))
      await screen.findByText('Varrendo…')
      expect(ultima('iniciar_varredura')?.[1]).toEqual({ caminho: '/casa/convidado' })
    })

    it('pasta de nuvem é recusada (RN23a): mostra o motivo e não oferece nem tentar de novo nem ajustes', async () => {
      rejeitar('nuvem', 'É uma pasta de nuvem (OneDrive, iCloud, Dropbox ou Google Drive).')
      await analisarInicio()
      expect(await screen.findByRole('heading', { name: 'Pasta de nuvem não é analisada' })).toBeInTheDocument()
      expect(screen.getByText('Nuvem · não analisada')).toBeInTheDocument()
      expect(screen.getByText(/É uma pasta de nuvem/)).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: 'Tentar de novo' })).toBeNull()
      expect(screen.queryByRole('button', { name: 'Abrir ajustes de privacidade' })).toBeNull()
      expect(botao('Escolher outra pasta')).toBeInTheDocument()
    })

    it.each([
      ['inexistente', 'A pasta não existe mais.', 'A pasta não existe mais'],
      ['ocupado', 'Já existe uma varredura em andamento.', 'Já existe uma varredura em andamento'],
      ['leitura', 'Não foi possível ler a pasta (erro).', 'Não foi possível ler a pasta'],
    ])('erro %s tem título próprio e Tentar de novo', async (tipo, mensagem, titulo) => {
      rejeitar(tipo, mensagem)
      await analisarInicio()
      expect(await screen.findByRole('heading', { name: titulo })).toBeInTheDocument()
      expect(botao('Tentar de novo')).toBeInTheDocument()
      expect(screen.queryByRole('button', { name: 'Abrir ajustes de privacidade' })).toBeNull()
    })

    it('varredura que falha no meio também cai na tela de erro', async () => {
      abrir()
      fireEvent.click(await screen.findByRole('button', { name: 'Analisar Início' }))
      await screen.findByText('Varrendo…')
      await eventos.emitir('explorar-fim', { ...FIM_CONCLUIDA, estado: 'falhou', mensagem: 'Disco desconectado.' })
      expect(await screen.findByText(/Disco desconectado\./)).toBeInTheDocument()
      expect(screen.getByRole('alert')).toBeInTheDocument()
    })
  })
})
