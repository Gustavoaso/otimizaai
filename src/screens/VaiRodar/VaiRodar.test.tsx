import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { invoke } from '@tauri-apps/api/core'
import { VaiRodar } from './VaiRodar'
import { Capa } from './Capa'
import { letraInicial, urlCapa } from '../../hooks/jogos'
import {
  AVALIACAO_AJUSTES,
  AVALIACAO_ERRO_LEITURA,
  AVALIACAO_NAO_RODA,
  AVALIACAO_RODA,
  AVALIACAO_SEM_GPU,
  ORBITAL,
  TITAN,
  VALE,
  avaliacao,
  responderJogos,
} from '../../testes/jogos-simulado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)
const argsDaUltima = (nome: string) => chamadas(nome)[chamadas(nome).length - 1]?.[1]

async function abrirJogo(nome: string, avaliacoes: Parameters<typeof responderJogos>[0], busca?: Parameters<typeof responderJogos>[1]) {
  invokeMock.mockImplementation(responderJogos(avaliacoes, busca))
  render(<VaiRodar />)
  await userEvent.click(await screen.findByRole('button', { name: new RegExp(nome) }))
}

describe('Vai rodar?: busca e estados vazios', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('estado 1: lista o catálogo e explica o semáforo antes de escolher', async () => {
    invokeMock.mockImplementation(responderJogos())
    render(<VaiRodar />)
    expect(await screen.findByRole('button', { name: /Orbital Frontier/ })).toBeInTheDocument()
    expect(screen.getByText('Jogos do catálogo')).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Semáforo sem resultado' })).toBeInTheDocument()
    expect(screen.getByText(/nada é enviado/)).toBeInTheDocument()
    expect(chamadas('avaliar_jogo')).toHaveLength(0)
  })

  it('estado 6: jogo não encontrado mostra parecidos e permite limpar a busca', async () => {
    const busca = (q: string) =>
      q === '' ? { jogos: [ORBITAL, VALE], parecidos: [] } : { jogos: [], parecidos: [VALE] }
    invokeMock.mockImplementation(responderJogos({}, busca))
    render(<VaiRodar />)
    await screen.findByRole('button', { name: /Orbital Frontier/ })
    await userEvent.type(screen.getByRole('searchbox', { name: 'Buscar jogo no catálogo do app' }), 'Cyber Ronin Z')
    expect(await screen.findByRole('heading', { name: 'Nenhum jogo encontrado para "Cyber Ronin Z"' })).toBeInTheDocument()
    expect(screen.getByText(/Ele não busca na internet/)).toBeInTheDocument()
    expect(screen.getByText('Você quis dizer')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Limpar busca' }))
    expect(await screen.findByText('Jogos do catálogo')).toBeInTheDocument()
    expect(screen.queryByText('Você quis dizer')).not.toBeInTheDocument()
  })

  it('sem parecidos não mostra "Você quis dizer"', async () => {
    invokeMock.mockImplementation(responderJogos({}, q => ({ jogos: q ? [] : [VALE], parecidos: [] })))
    render(<VaiRodar />)
    await screen.findByRole('button', { name: /Vale das Sombras/ })
    await userEvent.type(screen.getByRole('searchbox'), 'xyz')
    await screen.findByRole('heading', { name: /Nenhum jogo encontrado/ })
    expect(screen.queryByText('Você quis dizer')).not.toBeInTheDocument()
  })

  it('erro ao ler o catálogo local avisa em vez de ficar vazio', async () => {
    invokeMock.mockRejectedValue('falhou')
    render(<VaiRodar />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível ler o catálogo do app')
  })
})

describe('Vai rodar?: resultados', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('estado 2: roda, com os seis critérios, símbolo e texto, sem faixa de FPS', async () => {
    await abrirJogo('Vale das Sombras', { vale: AVALIACAO_RODA })
    expect(await screen.findByText('Os 6 critérios atendem o recomendado.')).toBeInTheDocument()
    expect(screen.getByRole('img', { name: 'Semáforo: Roda' })).toBeInTheDocument()
    expect(chamadas('avaliar_jogo')[0]?.[1]).toEqual({ jogoId: 'vale', placaId: null })
    const tabela = screen.getByRole('table')
    expect(within(tabela).getAllByRole('row')).toHaveLength(7)
    expect(within(tabela).getAllByText('Atende o recomendado')).toHaveLength(6)
    expect(within(tabela).getByText('nível 9 de 10')).toBeInTheDocument()
    expect(screen.getByText(/Sem faixa de FPS/)).toBeInTheDocument()
    expect(screen.getByText(/versão 2026.12/)).toBeInTheDocument()
  })

  it('estado 3: roda com ajustes mostra a faixa só como "estimativa, não medição"', async () => {
    await abrirJogo('Orbital Frontier', { orbital: AVALIACAO_AJUSTES })
    expect(await screen.findByText('2 critérios no mínimo: GPU e VRAM.')).toBeInTheDocument()
    expect(screen.getByText('40 a 55 FPS')).toBeInTheDocument()
    expect(screen.getByText('estimativa, não medição')).toBeInTheDocument()
    expect(screen.getByText('Confiança média')).toBeInTheDocument()
    expect(screen.getAllByText('Só o mínimo')).toHaveLength(2)
    expect(screen.queryByText(/Sem faixa de FPS/)).not.toBeInTheDocument()
  })

  it('estado 4: provavelmente não roda diz o que mudaria e marca as linhas com texto', async () => {
    await abrirJogo('Titan Siege 2', { titan: AVALIACAO_NAO_RODA })
    expect(await screen.findByRole('img', { name: 'Semáforo: Provavelmente não roda' })).toBeInTheDocument()
    expect(screen.getAllByText('Abaixo do mínimo')).toHaveLength(2)
    expect(screen.getByText(/O que mudaria o resultado: um processador mais forte/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Escolher a placa na lista' })).not.toBeInTheDocument()
  })

  it('estado 5: sem GPU não há veredito e a placa escolhida na lista conclui', async () => {
    const informada = avaliacao(VALE, {
      placa_informada: true,
      criterios: AVALIACAO_RODA.criterios.map(c => (c.id === 'gpu' ? { ...c, detalhe: 'informada por você · nível 8 de 10' } : c)),
    })
    let atual = AVALIACAO_SEM_GPU
    invokeMock.mockImplementation(async (comando, args) => {
      if (comando === 'avaliar_jogo') return (args as { placaId: string | null }).placaId ? informada : atual
      return responderJogos({ vale: atual })(comando, args)
    })
    render(<VaiRodar />)
    await userEvent.click(await screen.findByRole('button', { name: /Vale das Sombras/ }))
    expect(await screen.findByRole('img', { name: 'Semáforo sem resultado' })).toBeInTheDocument()
    expect(screen.getAllByText('Sem veredito').length).toBeGreaterThan(0)
    expect(screen.getByText('Não sei avaliar GPU e VRAM. Os outros 4 critérios foram lidos e comparados.')).toBeInTheDocument()
    expect(screen.getAllByText('Não sei avaliar')).toHaveLength(2)

    await userEvent.click(screen.getByRole('button', { name: 'Escolher a placa na lista' }))
    await userEvent.type(screen.getByRole('searchbox', { name: 'Filtrar placas' }), 'rtx')
    expect(screen.queryByRole('button', { name: /RX 580/ })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: /GeForce RTX 4070/ }))

    expect(await screen.findByText(/foi informada por você/)).toBeInTheDocument()
    expect(argsDaUltima('avaliar_jogo')).toEqual({ jogoId: 'vale', placaId: 'geforce-rtx-4070' })
    expect(screen.getByRole('img', { name: 'Semáforo: Roda' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Escolher a placa na lista' })).not.toBeInTheDocument()

    // Voltar à placa detectada refaz a leitura sem a placa informada
    atual = AVALIACAO_SEM_GPU
    await userEvent.click(screen.getByRole('button', { name: 'Voltar à placa detectada' }))
    expect(await screen.findByRole('button', { name: 'Escolher a placa na lista' })).toBeInTheDocument()
    expect(argsDaUltima('avaliar_jogo')).toEqual({ jogoId: 'vale', placaId: null })
  })

  it('estado 7: erro de leitura mostra o que deu para ler, sem veredito, e tenta de novo', async () => {
    await abrirJogo('Vale das Sombras', { vale: AVALIACAO_ERRO_LEITURA })
    const caixa = await screen.findByRole('alert')
    expect(caixa).toHaveTextContent('Não consegui ler o hardware')
    expect(caixa).toHaveTextContent('Não consegui ler CPU, GPU, VRAM e Disco.')
    expect(screen.getAllByText('Não lido')).toHaveLength(4)
    expect(screen.getByText('16 GB')).toBeInTheDocument()
    expect(screen.getByText(/Nada é estimado no lugar/)).toBeInTheDocument()
    expect(screen.queryByRole('img', { name: /Semáforo/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Escolher a placa na lista' })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Tentar de novo' }))
    await waitFor(() => expect(chamadas('avaliar_jogo')).toHaveLength(2))
  })

  it('falha do command (jogo recusado) vira aviso com Tentar de novo, não tela vazia', async () => {
    await abrirJogo('Vale das Sombras', { vale: new Error('Jogo não encontrado no catálogo do app.') })
    expect(await screen.findByRole('alert')).toHaveTextContent('Jogo não encontrado no catálogo do app.')
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeInTheDocument()
  })

  it('digitar de novo volta à lista e descarta o resultado', async () => {
    await abrirJogo('Vale das Sombras', { vale: AVALIACAO_RODA })
    await screen.findByRole('table')
    await userEvent.type(screen.getByRole('searchbox', { name: 'Buscar jogo no catálogo do app' }), 'x')
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
    expect(await screen.findByText('Resultados')).toBeInTheDocument()
  })

  it('mostra o jogo escolhido enquanto lê o hardware', async () => {
    invokeMock.mockImplementation((comando: string, args?: unknown) =>
      comando === 'avaliar_jogo' ? new Promise(() => {}) : responderJogos()(comando, args),
    )
    render(<VaiRodar />)
    await userEvent.click(await screen.findByRole('button', { name: /Titan Siege 2/ }))
    expect(screen.getByRole('status')).toHaveTextContent('Lendo o hardware')
    expect(screen.getAllByText(TITAN.nome).length).toBeGreaterThan(0)
  })
})

describe('Capa do jogo', () => {
  afterEach(cleanup)

  it('monta o endereço da CDN do Steam só com o código do jogo', () => {
    expect(urlCapa(1245620)).toBe('https://cdn.cloudflare.steamstatic.com/steam/apps/1245620/header.jpg')
    expect(urlCapa(null)).toBeNull()
    expect(urlCapa(0)).toBeNull()
    expect(urlCapa(-5)).toBeNull()
    expect(urlCapa(1.5)).toBeNull()
  })

  it('usa a imagem da CDN quando há código', () => {
    const { container } = render(<Capa jogo={ORBITAL} />)
    expect(container.querySelector('img')).toHaveAttribute('src', 'https://cdn.cloudflare.steamstatic.com/steam/apps/111/header.jpg')
  })

  it('cai para a letra inicial se a imagem falhar (sem rede)', () => {
    const { container } = render(<Capa jogo={ORBITAL} />)
    fireEvent.error(container.querySelector('img') as HTMLImageElement)
    expect(container.querySelector('img')).toBeNull()
    expect(container).toHaveTextContent('O')
  })

  it('sem código do jogo mostra a letra inicial e não pede imagem', () => {
    const { container } = render(<Capa jogo={VALE} grande />)
    expect(container.querySelector('img')).toBeNull()
    expect(container).toHaveTextContent('V')
  })

  it('letra inicial de nome vazio ou com espaços', () => {
    expect(letraInicial('  zelda')).toBe('Z')
    expect(letraInicial('')).toBe('?')
  })
})

describe('Vai rodar?: itens da parte B (RN25)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('marca "Detectado neste PC" só nos jogos instalados', async () => {
    invokeMock.mockImplementation(responderJogos({}, undefined, ['orbital']))
    render(<VaiRodar />)
    const orbital = await screen.findByRole('button', { name: /Orbital Frontier/ })
    expect(within(orbital).getByText('Detectado neste PC')).toBeInTheDocument()
    expect(within(screen.getByRole('button', { name: /Vale das Sombras/ })).queryByText('Detectado neste PC')).not.toBeInTheDocument()
  })

  it('sem resposta da detecção, a lista segue sem o chip', async () => {
    invokeMock.mockImplementation(async (c: string, a?: unknown) => {
      if (c === 'get_jogos_detectados') throw 'falhou'
      return responderJogos()(c, a)
    })
    render(<VaiRodar />)
    await screen.findByRole('button', { name: /Orbital Frontier/ })
    expect(screen.queryByText('Detectado neste PC')).not.toBeInTheDocument()
  })

  it('mostra "Ajustes que costumam resolver" e a nota de quem mediu o jogo', async () => {
    const a = avaliacao(ORBITAL, { ...AVALIACAO_AJUSTES, ajustes: 'Texturas em Médio e sombras em Baixo.', medicao_propria: { media_fps: 52, erro_pct: 5.77 } })
    await abrirJogo('Orbital Frontier', { orbital: a })
    expect(await screen.findByText('Ajustes que costumam resolver')).toBeInTheDocument()
    expect(screen.getByText(/Texturas em Médio e sombras em Baixo\. O app não altera/)).toBeInTheDocument()
    expect(screen.getByText(/Você mediu este jogo \(RN25\): a estimativa errou 6%\. Veja em Benchmark de FPS/)).toBeInTheDocument()
  })

  it('medição sem faixa estimada mostra só a média; sem medição não mostra a nota', async () => {
    await abrirJogo('Orbital Frontier', { orbital: avaliacao(ORBITAL, { medicao_propria: { media_fps: 52.4, erro_pct: null } }) })
    expect(await screen.findByText(/média de 52 FPS, sem faixa estimada/)).toBeInTheDocument()
    cleanup()
    await abrirJogo('Vale das Sombras', { vale: AVALIACAO_RODA })
    await screen.findByText('Os 6 critérios atendem o recomendado.')
    expect(screen.queryByText(/Você mediu este jogo/)).not.toBeInTheDocument()
    expect(screen.queryByText('Ajustes que costumam resolver')).not.toBeInTheDocument()
  })

  it('"Ver detalhes" do erro de leitura expande e recolhe o texto técnico', async () => {
    await abrirJogo('Vale das Sombras', { vale: AVALIACAO_ERRO_LEITURA })
    await screen.findByRole('alert')
    expect(screen.queryByText('A leitura demorou demais e foi cancelada.')).not.toBeInTheDocument()
    const botao = screen.getByRole('button', { name: 'Ver detalhes' })
    expect(botao).toHaveAttribute('aria-expanded', 'false')
    await userEvent.click(botao)
    expect(screen.getByText('A leitura demorou demais e foi cancelada.')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Esconder detalhes' }))
    expect(screen.queryByText('A leitura demorou demais e foi cancelada.')).not.toBeInTheDocument()
  })
})
