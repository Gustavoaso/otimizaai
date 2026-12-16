import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { Otimizacoes } from './Otimizacoes'
import { responderOtimizacoes } from '../../testes/otimizacoes-simulado'
import type { ItemAvancado, ItemVisivelAvancado, ListaAvancado, PlanoVisivel, ResultadoAcao } from '../../hooks/avancado'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)

function item(id: ItemAvancado, titulo: string, extra: Partial<ItemVisivelAvancado> = {}): ItemVisivelAvancado {
  const alto = id === 'vbs_hvci' || id === 'mitigacoes_cpu'
  return {
    item: id,
    titulo,
    descricao: `Descrição de ${titulo}`,
    risco: alto ? 'alto' : 'medio',
    vale: id === 'hags' || id === 'mitigacoes_cpu' ? 'apos_reiniciar' : 'na_hora',
    exige_confirmacao: alto,
    aviso: alto ? 'Isso reduz a segurança do Windows.' : null,
    aplicado: false,
    indisponivel: null,
    erro_leitura: null,
    reinicio_pendente: false,
    registro_id: null,
    aplicado_em: null,
    ...extra,
  }
}

function lista(trocas: Partial<Record<ItemAvancado, Partial<ItemVisivelAvancado>>> = {}, resto: Partial<ListaAvancado> = {}): ListaAvancado {
  return {
    disponivel: true,
    motivo: null,
    itens: [
      item('telemetria', 'Telemetria opcional', trocas.telemetria),
      item('hags', 'Agendamento de GPU por hardware (HAGS)', trocas.hags),
      item('vbs_hvci', 'VBS / HVCI', trocas.vbs_hvci),
      item('mitigacoes_cpu', 'Mitigações de CPU', trocas.mitigacoes_cpu),
    ],
    mitos: ['Limpar a RAM a cada minuto', 'Desfragmentar o SSD', 'Apagar a pasta Prefetch', 'Desligar o arquivo de paginação', 'Desligar todos os serviços do Windows'].map(titulo => ({
      titulo,
      motivo: `Motivo: ${titulo}`,
      selo: 'Sem ganho comprovado',
    })),
    fase: { tipo: 'ocioso' },
    ...resto,
  }
}

function plano(it: ItemAvancado, titulo: string, acao: PlanoVisivel['acao'] = 'aplicar'): PlanoVisivel {
  const alto = (it === 'vbs_hvci' || it === 'mitigacoes_cpu') && acao === 'aplicar'
  return {
    id: `plano-${it}-${acao}`,
    item: it,
    acao,
    titulo,
    risco: alto ? 'alto' : 'medio',
    vale: it === 'hags' || it === 'mitigacoes_cpu' ? 'apos_reiniciar' : 'na_hora',
    exige_confirmacao: alto,
    confirmado: false,
    aviso: alto ? 'Isso reduz a segurança do Windows.' : null,
  }
}

function resultado(it: ItemAvancado, estado: ResultadoAcao['estado'], extra: Partial<ResultadoAcao> = {}): ResultadoAcao {
  return { item: it, acao: 'aplicar', estado, vale_apos_reiniciar: false, motivo: null, registro_id: null, ...extra }
}

type Trocas = Record<string, unknown>

async function abrirAvancado(avancado: ListaAvancado | string = lista(), trocas: Trocas = {}) {
  const base = responderOtimizacoes()
  invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
    if (comando === 'get_avancado') {
      if (typeof avancado === 'string') throw avancado
      return avancado
    }
    if (comando in trocas) {
      const v = trocas[comando]
      return typeof v === 'function' ? (v as (a: unknown) => unknown)(args) : v
    }
    return base(comando)
  })
  render(<Otimizacoes />)
  await screen.findByRole('heading', { name: /Desempenho/ })
  fireEvent.click(screen.getByRole('tab', { name: 'Avançado' }))
}

describe('Otimizações: Avançado (RN24b)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('não lê o registro antes de a aba Avançado abrir', async () => {
    invokeMock.mockImplementation(responderOtimizacoes())
    render(<Otimizacoes />)
    await screen.findByRole('heading', { name: /Desempenho/ })
    expect(chamadas('get_avancado')).toHaveLength(0)
  })

  it('mostra os itens com risco e quando vale (texto, não só cor)', async () => {
    await abrirAvancado()
    expect(await screen.findByRole('heading', { name: 'Avançado' })).toBeInTheDocument()
    expect(chamadas('get_avancado')).toHaveLength(1)
    expect(screen.getByText('Telemetria opcional')).toBeInTheDocument()
    expect(screen.getAllByText('Risco médio')).toHaveLength(2)
    expect(screen.getAllByText('Risco alto')).toHaveLength(2)
    expect(screen.getAllByText('Vale após reiniciar')).toHaveLength(2)
    expect(screen.getAllByText('Vale na hora')).toHaveLength(2)
    // Nada vem aplicado nem marcado
    expect(screen.getByRole('button', { name: 'Aplicar Telemetria opcional' })).toHaveTextContent('Aplicar')
    expect(screen.getByRole('button', { name: 'Aplicar VBS / HVCI' })).toHaveTextContent('Aplicar…')
  })

  it('mostra os cinco mitos sem nenhum botão de ação', async () => {
    await abrirAvancado()
    const secao = (await screen.findByRole('heading', { name: 'Mitos' })).closest('section') as HTMLElement
    expect(within(secao).getAllByText('Sem ganho comprovado')).toHaveLength(5)
    expect(within(secao).queryByRole('button')).not.toBeInTheDocument()
  })

  it('risco médio: planeja e executa mandando só o id do plano, sem a caixa de confirmação', async () => {
    const p = plano('hags', 'Agendamento de GPU por hardware (HAGS)')
    await abrirAvancado(lista(), {
      planejar_avancado: p,
      executar_plano_avancado: resultado('hags', 'aplicado', { vale_apos_reiniciar: true }),
    })
    fireEvent.click(await screen.findByRole('button', { name: /Aplicar Agendamento/ }))
    await waitFor(() => expect(chamadas('executar_plano_avancado')).toHaveLength(1))
    expect(chamadas('planejar_avancado')[0]?.[1]).toEqual({ item: 'hags', acao: 'aplicar' })
    expect(chamadas('executar_plano_avancado')[0]?.[1]).toEqual({ planoId: p.id })
    expect(chamadas('confirmar_plano_avancado')).toHaveLength(0)
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })

  it('risco alto: abre a caixa com Cancelar em foco; cancelar não confirma nem executa', async () => {
    await abrirAvancado(lista(), { planejar_avancado: plano('vbs_hvci', 'VBS / HVCI') })
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar VBS / HVCI' }))
    const caixa = await screen.findByRole('dialog', { name: 'Desligar VBS / HVCI?' })
    expect(within(caixa).getByText('Isso reduz a segurança do Windows.')).toBeInTheDocument()
    expect(within(caixa).getByText(/permissão de administrador/)).toBeInTheDocument()
    expect(within(caixa).getByRole('button', { name: 'Cancelar' })).toHaveFocus()

    fireEvent.click(within(caixa).getByRole('button', { name: 'Cancelar' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('confirmar_plano_avancado')).toHaveLength(0)
    expect(chamadas('executar_plano_avancado')).toHaveLength(0)
  })

  it('risco alto: confirmar chama confirmar e depois executar, só com o id do plano', async () => {
    const p = plano('vbs_hvci', 'VBS / HVCI')
    await abrirAvancado(lista(), {
      planejar_avancado: p,
      confirmar_plano_avancado: { ...p, confirmado: true },
      executar_plano_avancado: resultado('vbs_hvci', 'aplicado'),
    })
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar VBS / HVCI' }))
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Desligar VBS / HVCI' }))
    await waitFor(() => expect(chamadas('executar_plano_avancado')).toHaveLength(1))
    expect(chamadas('confirmar_plano_avancado')[0]?.[1]).toEqual({ planoId: p.id })
    expect(chamadas('executar_plano_avancado')[0]?.[1]).toEqual({ planoId: p.id })
    const ordem = invokeMock.mock.calls.map(([c]) => c)
    expect(ordem.indexOf('confirmar_plano_avancado')).toBeLessThan(ordem.indexOf('executar_plano_avancado'))
  })

  it('aguardando o UAC: o item mostra "Aguardando permissão" e os outros ficam travados', async () => {
    let liberar: (r: ResultadoAcao) => void = () => {}
    const espera = new Promise<ResultadoAcao>(r => (liberar = r))
    await abrirAvancado(lista(), {
      planejar_avancado: plano('hags', 'Agendamento de GPU por hardware (HAGS)'),
      executar_plano_avancado: () => espera,
    })
    fireEvent.click(await screen.findByRole('button', { name: /Aplicar Agendamento/ }))
    expect(await screen.findByText('Aguardando permissão')).toBeInTheDocument()
    expect(screen.getByText(/O Windows pediu permissão de administrador/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Aplicar Telemetria opcional' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Aplicar VBS / HVCI' })).toBeDisabled()

    await act(async () => liberar(resultado('hags', 'aplicado')))
    await waitFor(() => expect(screen.queryByText('Aguardando permissão')).not.toBeInTheDocument())
  })

  it('aguardando vindo do backend (fase da lista) também trava e mostra a espera', async () => {
    await abrirAvancado(lista({}, { fase: { tipo: 'aguardando_permissao', item: 'telemetria' } }))
    expect(await screen.findByText('Aguardando permissão')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Aplicar VBS / HVCI' })).toBeDisabled()
  })

  it('permissão negada: diz que nada mudou, com texto, e oferece "Tentar de novo"', async () => {
    await abrirAvancado(lista(), {
      planejar_avancado: plano('telemetria', 'Telemetria opcional'),
      executar_plano_avancado: resultado('telemetria', 'negado'),
    })
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar Telemetria opcional' }))
    expect(await screen.findByText('Permissão negada. Nada foi alterado.')).toBeInTheDocument()
    expect(screen.getByText(/O item continua como estava/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Tentar de novo/ }))
    await waitFor(() => expect(chamadas('planejar_avancado')).toHaveLength(2))
    expect(chamadas('planejar_avancado')[1]?.[1]).toEqual({ item: 'telemetria', acao: 'aplicar' })
  })

  it('falha ao aplicar mostra o motivo que o backend deu', async () => {
    await abrirAvancado(lista(), {
      planejar_avancado: plano('telemetria', 'Telemetria opcional'),
      executar_plano_avancado: resultado('telemetria', 'falhou', { motivo: 'O Windows não confirmou a mudança.' }),
    })
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar Telemetria opcional' }))
    expect(await screen.findByText(/O Windows não confirmou a mudança/)).toBeInTheDocument()
    expect(screen.getByText('Não foi possível concluir.')).toBeInTheDocument()
  })

  it('aplicado com reinício pendente: selo "Vale após reiniciar", aviso de valor guardado e Desfazer', async () => {
    const p = plano('hags', 'Agendamento de GPU por hardware (HAGS)', 'desfazer')
    await abrirAvancado(lista({ hags: { aplicado: true, reinicio_pendente: true, registro_id: 9, aplicado_em: 1_765_000_000 } }), {
      planejar_avancado: p,
      executar_plano_avancado: resultado('hags', 'desfeito', { acao: 'desfazer' }),
    })
    expect(await screen.findByText(/Vale após reiniciar o Windows\. Valor anterior guardado\./)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Aplicar Agendamento/ })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Desfazer Agendamento/ }))
    await waitFor(() => expect(chamadas('executar_plano_avancado')).toHaveLength(1))
    expect(chamadas('planejar_avancado')[0]?.[1]).toEqual({ item: 'hags', acao: 'desfazer' })
    expect(chamadas('executar_plano_avancado')[0]?.[1]).toEqual({ planoId: p.id })
    expect(await screen.findByText('Desfeito.')).toBeInTheDocument()
  })

  it('aplicar que alterou só parte (falhou com registro_id): oferece Desfazer em vez de "Tentar de novo"', async () => {
    const p = plano('vbs_hvci', 'VBS / HVCI')
    await abrirAvancado(lista(), {
      planejar_avancado: p,
      confirmar_plano_avancado: { ...p, confirmado: true },
      executar_plano_avancado: resultado('vbs_hvci', 'falhou', { registro_id: 7, motivo: 'Use o Desfazer.' }),
    })
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar VBS / HVCI' }))
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Desligar VBS / HVCI' }))
    expect(await screen.findByText(/Use o Desfazer/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Tentar de novo/ })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Desfazer VBS/ }))
    await waitFor(() => expect(chamadas('planejar_avancado')).toHaveLength(2))
    expect(chamadas('planejar_avancado')[1]?.[1]).toEqual({ item: 'vbs_hvci', acao: 'desfazer' })
  })

  it('item não aplicado, mas com registro_id após recarregar: mostra Desfazer e não Aplicar', async () => {
    await abrirAvancado(lista({ vbs_hvci: { aplicado: false, registro_id: 5 } }), {
      planejar_avancado: plano('vbs_hvci', 'VBS / HVCI', 'desfazer'),
    })
    expect(await screen.findByRole('button', { name: /Desfazer VBS/ })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Aplicar VBS / HVCI' })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Desfazer VBS/ }))
    await waitFor(() => expect(chamadas('planejar_avancado')).toHaveLength(1))
    expect(chamadas('planejar_avancado')[0]?.[1]).toEqual({ item: 'vbs_hvci', acao: 'desfazer' })
  })

  it('desfazer item que vale após reiniciar avisa isso, mesmo sem o backend marcar o resultado', async () => {
    await abrirAvancado(lista({ hags: { aplicado: true, registro_id: 9 } }), {
      planejar_avancado: plano('hags', 'Agendamento de GPU por hardware (HAGS)', 'desfazer'),
      executar_plano_avancado: resultado('hags', 'desfeito', { acao: 'desfazer', vale_apos_reiniciar: false }),
    })
    fireEvent.click(await screen.findByRole('button', { name: /Desfazer Agendamento/ }))
    expect(await screen.findByText(/Vale após reiniciar o Windows\./)).toBeInTheDocument()
  })

  it('indisponível (BIOS ou política): sem botão de aplicar e com o motivo escrito', async () => {
    await abrirAvancado(lista({ vbs_hvci: { indisponivel: 'a política da sua organização controla este recurso.' } }))
    expect(await screen.findByText(/a política da sua organização controla este recurso/)).toBeInTheDocument()
    expect(screen.getByText('Indisponível')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Aplicar VBS / HVCI' })).not.toBeInTheDocument()
  })

  it('mostra a seção Drivers dentro do Avançado, lendo uma vez', async () => {
    await abrirAvancado(lista(), { get_drivers: { estado: 'lido', drivers: [] } })
    expect(await screen.findByRole('heading', { name: 'Drivers' })).toBeInTheDocument()
    expect(await screen.findByText('Nenhum driver listado')).toBeInTheDocument()
    expect(chamadas('get_drivers')).toHaveLength(1)
  })

  it('mostra a seção Pagefile dentro do Avançado, lendo uma vez', async () => {
    await abrirAvancado()
    expect(await screen.findByRole('heading', { name: 'Arquivo de paginação (pagefile)' })).toBeInTheDocument()
    expect(await screen.findByText('Sim, pelo sistema')).toBeInTheDocument()
    expect(chamadas('get_pagefile')).toHaveLength(1)
  })

  it('fora do Windows mostra que o Avançado está indisponível, com o motivo', async () => {
    await abrirAvancado({ disponivel: false, motivo: 'Só Windows.', itens: [], mitos: [], fase: { tipo: 'ocioso' } })
    expect(await screen.findByRole('heading', { name: 'Avançado indisponível neste sistema' })).toBeInTheDocument()
    expect(screen.getByText('Só Windows.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Aplicar/ })).not.toBeInTheDocument()
  })

  it('erro ao ler: mostra a mensagem e deixa tentar de novo', async () => {
    await abrirAvancado('Não consegui ler o registro.')
    expect(await screen.findByText('Não consegui ler o registro.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Tentar de novo/ })).toBeInTheDocument()
  })

  it('erro do plano (ex.: já aplicado) aparece como alerta e não executa', async () => {
    const base = lista()
    invokeMock.mockImplementation(async (comando: string) => {
      if (comando === 'get_avancado') return base
      if (comando === 'planejar_avancado') throw 'Este item já está aplicado.'
      return responderOtimizacoes()(comando)
    })
    render(<Otimizacoes />)
    await screen.findByRole('heading', { name: /Desempenho/ })
    fireEvent.click(screen.getByRole('tab', { name: 'Avançado' }))
    fireEvent.click(await screen.findByRole('button', { name: 'Aplicar Telemetria opcional' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Este item já está aplicado.')
    expect(chamadas('executar_plano_avancado')).toHaveLength(0)
  })
})
