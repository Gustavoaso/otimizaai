import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { Otimizacoes } from './Otimizacoes'
import { responderOtimizacoes } from '../../testes/otimizacoes-simulado'
import type { ItemMinimo, ItemVisivelMinimo, ListaModoMinimo, PlanoModoMinimo, ResultadoModoMinimo } from '../../hooks/modoMinimo'
import type { LoteOtimizacao } from '../../hooks/otimizacoes'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)

// Dados fictícios no formato de servico.rs (campos em snake_case)
function item(id: ItemMinimo, titulo: string, extra: Partial<ItemVisivelMinimo> = {}): ItemVisivelMinimo {
  const seguro = id === 'fax' || id === 'retail_demo' || id === 'diag_track'
  return {
    item: id,
    grupo: seguro ? 'seguro' : 'depende_do_uso',
    titulo,
    descricao: `Descrição de ${titulo}`,
    perde: `Perde ${titulo}`,
    marcado_por_padrao: seguro,
    estado: 'ativo',
    servicos: [{ nome: `Svc${id}`, start: 3 }],
    erro_leitura: null,
    desfazivel: false,
    reinicio_pendente: false,
    ...extra,
  }
}

function lista(trocas: Partial<Record<ItemMinimo, Partial<ItemVisivelMinimo>>> = {}, resto: Partial<ListaModoMinimo> = {}): ListaModoMinimo {
  return {
    disponivel: true,
    motivo: null,
    itens: [
      item('fax', 'Fax', trocas.fax),
      item('retail_demo', 'Demonstração de loja', trocas.retail_demo),
      item('impressao', 'Impressão', trocas.impressao),
      item('bluetooth', 'Bluetooth', trocas.bluetooth),
      item('xbox', 'Xbox', trocas.xbox),
      item('mapas', 'Mapas', trocas.mapas),
    ],
    juntar: {
      id: 'svchost_juntar',
      titulo: 'Juntar serviços no mesmo processo',
      descricao: 'Descrição do juntar.',
      perde: 'Perde juntar.',
      marcado_por_padrao: false,
      servicos_juntos: [],
      desfazivel: false,
      reinicio_pendente: false,
    },
    ha_item_aplicado: false,
    reinicio_pendente: false,
    fase: { tipo: 'ocioso' },
    ...resto,
  }
}

const PLANO: PlanoModoMinimo = {
  id: 'plano-1',
  acao: 'aplicar',
  itens: [
    { item: 'fax', titulo: 'Fax', perde: 'Enviar fax pelo Windows.', servicos: ['Fax'], mexe_agora: ['Fax'] },
    { item: 'retail_demo', titulo: 'Demonstração de loja', perde: 'Nada no uso normal.', servicos: ['RetailDemo'], mexe_agora: [] },
  ],
  juntar: null,
  vale_apos_reiniciar: false,
  confirmado: false,
}

function resultado(estado: ResultadoModoMinimo['estado'], extra: Partial<ResultadoModoMinimo> = {}): ResultadoModoMinimo {
  return {
    acao: 'aplicar',
    estado,
    itens: [
      { item: 'fax', estado, efeito: estado === 'aplicado' ? 'parado_agora' : null, vale_apos_reiniciar: false, motivo: null },
      { item: 'retail_demo', estado, efeito: estado === 'aplicado' ? 'ja_parado' : null, vale_apos_reiniciar: false, motivo: null },
    ],
    juntar: null,
    vale_apos_reiniciar: false,
    motivo: null,
    ...extra,
  }
}

type Trocas = Record<string, unknown>

async function abrir(dados: ListaModoMinimo | string = lista(), trocas: Trocas = {}) {
  const base = responderOtimizacoes()
  invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
    if (comando === 'get_modo_minimo') {
      if (typeof dados === 'string') throw dados
      return dados
    }
    if (comando in trocas) {
      const v = trocas[comando]
      return typeof v === 'function' ? (v as (a: unknown) => unknown)(args) : v
    }
    return base(comando)
  })
  render(<Otimizacoes />)
  await screen.findByRole('heading', { name: /Desempenho/ })
  fireEvent.click(screen.getByRole('tab', { name: 'Modo mínimo' }))
}

const caixa = (nome: string) => screen.getByRole('checkbox', { name: `Marcar ${nome}` })

async function aplicarEConfirmar() {
  fireEvent.click(await screen.findByRole('button', { name: 'Aplicar…' }))
  const d = await screen.findByRole('dialog', { name: 'Aplicar o Modo mínimo?' })
  fireEvent.click(within(d).getByRole('button', { name: 'Aplicar' }))
}

describe('Otimizações: Modo mínimo (RN24d)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('não lê nada antes de a aba abrir', async () => {
    invokeMock.mockImplementation(responderOtimizacoes())
    render(<Otimizacoes />)
    await screen.findByRole('heading', { name: /Desempenho/ })
    expect(chamadas('get_modo_minimo')).toHaveLength(0)
  })

  it('lista por grupo com o que se perde e o estado em texto; só o Seguro vem marcado', async () => {
    await abrir(lista({ mapas: { estado: 'desligado' }, bluetooth: { estado: 'indisponivel', servicos: [] } }))
    expect(await screen.findByRole('heading', { name: 'Modo mínimo' })).toBeInTheDocument()
    expect(within(screen.getByRole('group', { name: 'Seguro' })).getAllByRole('checkbox')).toHaveLength(2)
    expect(within(screen.getByRole('group', { name: 'Depende do uso' })).getAllByRole('checkbox')).toHaveLength(4)
    expect(caixa('Fax')).toBeChecked()
    expect(caixa('Demonstração de loja')).toBeChecked()
    expect(caixa('Impressão')).not.toBeChecked()
    expect(caixa('Xbox')).not.toBeChecked()
    expect(screen.getByText('Perde Impressão')).toBeInTheDocument()
    expect(screen.getAllByText('Ativo')).toHaveLength(4)
    expect(screen.getByText('Desligado')).toBeInTheDocument()
    expect(screen.getByText('Indisponível')).toBeInTheDocument()
    // Já desligado ou ausente não dá para marcar
    expect(caixa('Mapas')).toBeDisabled()
    expect(caixa('Bluetooth')).toBeDisabled()
    // O ajuste de juntar vem desmarcado
    expect(caixa('Juntar serviços no mesmo processo (SvcHostSplitDisable)')).not.toBeChecked()
    expect(screen.getByText(/O app não promete um número de processos a menos/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Desfazer…' })).not.toBeInTheDocument()
  })

  it('marcar item e o ajuste vai no planejar, na ordem da lista, com juntarSvchost', async () => {
    await abrir(lista(), { planejar_modo_minimo: PLANO })
    fireEvent.click(await screen.findByRole('checkbox', { name: 'Marcar Xbox' }))
    fireEvent.click(caixa('Fax'))
    fireEvent.click(caixa('Juntar serviços no mesmo processo (SvcHostSplitDisable)'))
    expect(caixa('Xbox')).toBeChecked()
    expect(caixa('Fax')).not.toBeChecked()
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar…' }))
    await screen.findByRole('dialog')
    expect(chamadas('planejar_modo_minimo')[0]?.[1]).toEqual({ itens: ['retail_demo', 'xbox'], juntarSvchost: true })
  })

  it('sem nada marcado o Aplicar fica desligado', async () => {
    await abrir()
    fireEvent.click(await screen.findByRole('checkbox', { name: 'Marcar Fax' }))
    fireEvent.click(caixa('Demonstração de loja'))
    expect(screen.getByRole('button', { name: 'Aplicar…' })).toBeDisabled()
  })

  it('não há perfis: só o padrão vem marcado e o usuário marca item a item', async () => {
    await abrir()
    await screen.findByRole('checkbox', { name: 'Marcar Fax' })
    expect(screen.queryByRole('group', { name: 'Perfis' })).not.toBeInTheDocument()
    expect(caixa('Fax')).toBeChecked()
    expect(caixa('Xbox')).not.toBeChecked()
    fireEvent.click(caixa('Xbox'))
    expect(caixa('Xbox')).toBeChecked()
  })

  it('confirmação lista o que será desligado e o que se perde, com Cancelar em foco; cancelar não confirma nem executa', async () => {
    await abrir(lista(), { planejar_modo_minimo: PLANO })
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar…' }))
    const d = await screen.findByRole('dialog', { name: 'Aplicar o Modo mínimo?' })
    expect(within(d).getByText('Fax', { selector: 'b' })).toBeInTheDocument()
    expect(within(d).getByText('Demonstração de loja', { selector: 'b' })).toBeInTheDocument()
    expect(within(d).getByText('Você perde: Enviar fax pelo Windows.')).toBeInTheDocument()
    expect(within(d).getByText('Será parado agora: Fax')).toBeInTheDocument()
    expect(within(d).getByText(/valem após reiniciar/)).toBeInTheDocument()
    expect(within(d).getByText(/permissão de administrador \(UAC\)/)).toBeInTheDocument()
    // O foco entra num efeito do React: espera ele rodar (com a máquina carregada vem um tique depois)
    await waitFor(() => expect(within(d).getByRole('button', { name: 'Cancelar' })).toHaveFocus())

    fireEvent.click(within(d).getByRole('button', { name: 'Cancelar' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('confirmar_plano_modo_minimo')).toHaveLength(0)
    expect(chamadas('executar_plano_modo_minimo')).toHaveLength(0)
  })

  it('fluxo completo: planejar, confirmar e executar só com o id; "Aplicado" só depois do backend', async () => {
    let liberar: (r: ResultadoModoMinimo) => void = () => {}
    const espera = new Promise<ResultadoModoMinimo>(r => (liberar = r))
    await abrir(lista(), {
      planejar_modo_minimo: PLANO,
      confirmar_plano_modo_minimo: null,
      executar_plano_modo_minimo: () => espera,
    })
    await aplicarEConfirmar()
    expect(await screen.findByText(/O Windows pediu permissão de administrador/)).toBeInTheDocument()
    expect(screen.queryByText('Aplicado.')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Aplicar…' })).toBeDisabled()
    expect(caixa('Xbox')).toBeDisabled()

    await act(async () => liberar(resultado('aplicado')))
    expect(await screen.findByText('Aplicado.')).toBeInTheDocument()
    expect(screen.getByText(/Nada pendente de reinício\. Valor anterior guardado\./)).toBeInTheDocument()
    expect(screen.getByText('Fax: parado agora')).toBeInTheDocument()
    expect(screen.getByText('Demonstração de loja: já estava parado')).toBeInTheDocument()
    expect(chamadas('confirmar_plano_modo_minimo')[0]?.[1]).toEqual({ planoId: 'plano-1' })
    expect(chamadas('executar_plano_modo_minimo')[0]?.[1]).toEqual({ planoId: 'plano-1' })
    const ordem = invokeMock.mock.calls.map(([c]) => c)
    expect(ordem.indexOf('confirmar_plano_modo_minimo')).toBeLessThan(ordem.indexOf('executar_plano_modo_minimo'))
    // Relê o estado de verdade depois da ação
    await waitFor(() => expect(chamadas('get_modo_minimo')).toHaveLength(2))
  })

  it('serviço que não parou: o item aparece "desligado; vale após reiniciar" com o motivo, e o resto segue parado', async () => {
    await abrir(lista(), {
      planejar_modo_minimo: PLANO,
      confirmar_plano_modo_minimo: null,
      executar_plano_modo_minimo: resultado('aplicado', {
        vale_apos_reiniciar: true,
        itens: [
          { item: 'fax', estado: 'aplicado', efeito: 'vale_apos_reiniciar', vale_apos_reiniciar: true, motivo: 'Não parou agora: Fax. O item fica desligado e vale após reiniciar o Windows.' },
          { item: 'retail_demo', estado: 'aplicado', efeito: 'parado_agora', vale_apos_reiniciar: false, motivo: null },
        ],
      }),
    })
    await aplicarEConfirmar()
    expect(await screen.findByText(/Parte só vale após reiniciar o Windows/)).toBeInTheDocument()
    expect(screen.getByText(/Fax: desligado; vale após reiniciar/)).toBeInTheDocument()
    expect(screen.getByText(/Não parou agora: Fax/)).toBeInTheDocument()
    expect(screen.getByText('Demonstração de loja: parado agora')).toBeInTheDocument()
  })

  it('UAC negado: mostra a mensagem do backend e não diz "aplicado"', async () => {
    await abrir(lista(), {
      planejar_modo_minimo: PLANO,
      confirmar_plano_modo_minimo: null,
      executar_plano_modo_minimo: resultado('negado', { motivo: 'Permissão negada. Nada foi alterado.' }),
    })
    await aplicarEConfirmar()
    const nota = await screen.findByText('Permissão negada. Nada foi alterado.')
    expect(nota.closest('[role="status"]')).not.toHaveTextContent(/aplicado/i)
    expect(screen.queryByText('Aplicado.')).not.toBeInTheDocument()
  })

  it('falha: mostra o motivo do backend e não diz "aplicado"', async () => {
    await abrir(lista(), {
      planejar_modo_minimo: PLANO,
      confirmar_plano_modo_minimo: null,
      executar_plano_modo_minimo: resultado('falhou', { motivo: 'O Windows não confirmou a mudança.' }),
    })
    await aplicarEConfirmar()
    const nota = await screen.findByText(/O Windows não confirmou a mudança/)
    expect(nota.closest('[role="status"]')).toHaveTextContent('Não foi possível concluir.')
    expect(nota.closest('[role="status"]')).not.toHaveTextContent(/aplicado/i)
  })

  it('erro do executar (ex.: plano expirado) vira alerta, sem resultado de sucesso', async () => {
    await abrir(lista(), {
      planejar_modo_minimo: PLANO,
      confirmar_plano_modo_minimo: null,
      executar_plano_modo_minimo: () => Promise.reject('Esse plano expirou. Peça a ação de novo.'),
    })
    await aplicarEConfirmar()
    expect(await screen.findByRole('alert')).toHaveTextContent('Esse plano expirou. Peça a ação de novo.')
    expect(screen.queryByText('Aplicado.')).not.toBeInTheDocument()
  })

  it('Desfazer aparece com algo aplicado e segue planejar_desfazer, confirmar e executar', async () => {
    const plano: PlanoModoMinimo = { ...PLANO, id: 'plano-d', acao: 'desfazer', itens: [{ item: 'fax', titulo: 'Fax', perde: null, servicos: ['Fax'], mexe_agora: [] }] }
    await abrir(lista({ fax: { estado: 'desligado', desfazivel: true, reinicio_pendente: true } }, { ha_item_aplicado: true, reinicio_pendente: true }), {
      planejar_desfazer_modo_minimo: plano,
      confirmar_plano_modo_minimo: null,
      executar_plano_modo_minimo: resultado('desfeito', { acao: 'desfazer', itens: [{ item: 'fax', estado: 'desfeito', efeito: 'sem_inicio', vale_apos_reiniciar: false, motivo: null }] }),
    })
    expect(await screen.findByText('Vale após reiniciar')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Desfazer…' }))
    const d = await screen.findByRole('dialog', { name: 'Desfazer o Modo mínimo?' })
    expect(within(d).getByText('Volta ao valor anterior:')).toBeInTheDocument()
    await waitFor(() => expect(within(d).getByRole('button', { name: 'Cancelar' })).toHaveFocus())
    fireEvent.click(within(d).getByRole('button', { name: 'Desfazer' }))
    expect(await screen.findByText('Desfeito.')).toBeInTheDocument()
    expect(chamadas('planejar_desfazer_modo_minimo')).toHaveLength(1)
    expect(chamadas('executar_plano_modo_minimo')[0]?.[1]).toEqual({ planoId: 'plano-d' })
  })

  it('fase ocupada vinda do backend trava os botões e as caixas', async () => {
    await abrir(lista({}, { ha_item_aplicado: true, fase: { tipo: 'aguardando_permissao' } }))
    expect(await screen.findByText(/O Windows pediu permissão de administrador/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Aplicar…' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Desfazer…' })).toBeDisabled()
    expect(caixa('Fax')).toBeDisabled()
  })

  it('fora do Windows: diz que é só no Windows e não oferece ação', async () => {
    await abrir({ ...lista(), disponivel: false, motivo: 'Só Windows.', itens: [], juntar: null })
    expect(await screen.findByRole('heading', { name: 'Modo mínimo indisponível neste sistema' })).toBeInTheDocument()
    expect(screen.getByText('Só Windows.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Aplicar/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument()
  })

  it('erro ao ler: mostra a mensagem e deixa tentar de novo', async () => {
    await abrir('Não consegui ler o registro.')
    expect(await screen.findByText('Não consegui ler o registro.')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Tentar de novo/ }))
    await waitFor(() => expect(chamadas('get_modo_minimo')).toHaveLength(2))
  })

  it('histórico com registros modo_minimo: nomes legíveis e Desfazer leva à aba do Modo mínimo', async () => {
    const lote: LoteOtimizacao = {
      id: 3,
      criado_em: 1_765_000_000,
      origem: 'modo_minimo',
      apps_antes: null,
      apps_depois: null,
      itens: [
        { id: 10, lote_id: 3, criado_em: 1_765_000_000, tipo: 'modo_minimo', alvo: 'xbox', estado: 'aplicado' },
        { id: 11, lote_id: 3, criado_em: 1_765_000_000, tipo: 'modo_minimo', alvo: 'svchost_juntar', estado: 'aplicado' },
      ],
      pode_desfazer: true,
    }
    const base = responderOtimizacoes({ get_historico_otimizacoes: [lote] })
    invokeMock.mockImplementation(async (comando: string) => (comando === 'get_modo_minimo' ? lista() : base(comando)))
    render(<Otimizacoes />)
    await screen.findByRole('heading', { name: /Desempenho/ })
    fireEvent.click(screen.getByRole('tab', { name: /^Histórico/ }))
    expect(await screen.findByText('Modo mínimo', { selector: 'div' })).toBeInTheDocument()
    expect(screen.getByText('Xbox')).toBeInTheDocument()
    expect(screen.getByText('Juntar serviços no mesmo processo')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Desfazer no Modo mínimo' }))
    expect(chamadas('desfazer_lote_otimizacao')).toHaveLength(0)
    expect(screen.getByRole('tab', { name: 'Modo mínimo' })).toHaveAttribute('aria-selected', 'true')
    expect(await screen.findByRole('heading', { name: 'Modo mínimo' })).toBeInTheDocument()
  })
})
