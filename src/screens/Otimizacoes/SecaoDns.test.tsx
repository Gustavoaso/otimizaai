import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { SecaoDns } from './SecaoDns'
import type { AdaptadorDns, EstadoAdaptador, ListaDns } from '../../hooks/dns'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const chamadas = (nome: string) => invokeMock.mock.calls.filter(([c]) => c === nome)

const WIFI = 'aaaaaaaa-0000-0000-0000-000000000001'
const ETH = 'bbbbbbbb-0000-0000-0000-000000000002'

function wifi(estado: EstadoAdaptador = { tipo: 'livre' }, extra: Partial<AdaptadorDns> = {}): AdaptadorDns {
  return { id: WIFI, nome: 'Wi-Fi', descricao: 'Intel Wi-Fi 6E AX211', atual: { rotulo: 'Automático (DHCP)', servidor: 'automatico' }, bloqueio: null, estado, ...extra }
}
function ethernet(estado: EstadoAdaptador = { tipo: 'livre' }): AdaptadorDns {
  return { id: ETH, nome: 'Ethernet', descricao: 'Realtek PCIe GbE', atual: { rotulo: 'manual 192.168.0.1', servidor: null }, bloqueio: null, estado }
}

function lista(adaptadores: AdaptadorDns[], resto: Partial<ListaDns> = {}): ListaDns {
  return {
    disponivel: true,
    motivo: null,
    erro: null,
    servidores: [
      { servidor: 'automatico', nome: 'Automático', enderecos: [] },
      { servidor: 'cloudflare', nome: 'Cloudflare', enderecos: ['1.1.1.1', '1.0.0.1'] },
      { servidor: 'google', nome: 'Google', enderecos: ['8.8.8.8', '8.8.4.4'] },
    ],
    adaptadores,
    pendentes: adaptadores.filter(a => a.estado.tipo === 'pendente').length,
    em_andamento: null,
    segundos_contagem: 60,
    ...resto,
  }
}

function responder(l: unknown) {
  invokeMock.mockImplementation(async (comando: string) => (comando === 'get_dns' ? l : undefined))
}

describe('SecaoDns (RN24c.2)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('mostra o DNS atual de cada adaptador e o aviso de privacidade antes de qualquer clique', async () => {
    responder(lista([wifi(), ethernet()]))
    render(<SecaoDns />)
    expect(await screen.findByText('Automático (DHCP)')).toBeInTheDocument()
    expect(screen.getByText('manual 192.168.0.1')).toBeInTheDocument()
    expect(screen.getByText(/as consultas de nome .* passam a ir ao servidor escolhido, um terceiro/)).toBeInTheDocument()
    expect(screen.getByText(/Nenhuma opção marcada: o valor manual atual fica guardado/)).toBeInTheDocument()
    const grupo = screen.getByRole('radiogroup', { name: 'Servidor DNS de Wi-Fi' })
    expect(within(grupo).getByRole('radio', { name: 'Automático' })).toHaveAttribute('aria-checked', 'true')
    expect(within(grupo).getAllByRole('radio').map(r => r.textContent)).toEqual(['Automático', 'Cloudflare', 'Google'])
    expect(screen.getByRole('button', { name: 'Aplicar DNS em Wi-Fi' })).toBeDisabled()
  })

  it('confirma com Cancelar como padrão e só então pede a troca, mandando id e servidor da lista', async () => {
    responder(lista([wifi()]))
    render(<SecaoDns />)
    fireEvent.click(await screen.findByRole('radio', { name: 'Cloudflare' }))
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar DNS em Wi-Fi' }))
    const caixa = screen.getByRole('dialog', { name: 'Trocar o DNS do Wi-Fi?' })
    expect(within(caixa).getByRole('button', { name: 'Cancelar' })).toHaveFocus()
    expect(within(caixa).getByText(/1\.1\.1\.1 · 1\.0\.0\.1/)).toBeInTheDocument()
    expect(within(caixa).getByText(/passam a ir à Cloudflare, um terceiro/)).toBeInTheDocument()
    expect(within(caixa).getByText(/Sem clique, volta ao Automático \(DHCP\)/)).toBeInTheDocument()
    fireEvent.click(within(caixa).getByRole('button', { name: 'Cancelar' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(chamadas('trocar_dns')).toHaveLength(0)

    fireEvent.click(screen.getByRole('button', { name: 'Aplicar DNS em Wi-Fi' }))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Trocar DNS' }))
    await waitFor(() => expect(chamadas('trocar_dns')).toHaveLength(1))
    expect(chamadas('trocar_dns')[0]?.[1]).toEqual({ adaptador: WIFI, servidor: 'cloudflare' })
  })

  it('mostra o erro do backend quando a troca é recusada', async () => {
    invokeMock.mockImplementation(async (comando: string) => {
      if (comando === 'trocar_dns') throw 'Já existe uma troca de DNS em andamento. Espere terminar.'
      return lista([wifi()])
    })
    render(<SecaoDns />)
    fireEvent.click(await screen.findByRole('radio', { name: 'Google' }))
    fireEvent.click(screen.getByRole('button', { name: 'Aplicar DNS em Wi-Fi' }))
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Trocar DNS' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Já existe uma troca de DNS em andamento')
  })

  it('espera a permissão do Windows dizendo que nada mudou e que a contagem não começou', async () => {
    responder(lista([wifi({ tipo: 'aguardando_permissao', acao: 'aplicar', servidor: 'Cloudflare' }), ethernet()], { em_andamento: WIFI }))
    render(<SecaoDns />)
    expect(await screen.findByText(/Aguardando a permissão do Windows/)).toBeInTheDocument()
    expect(screen.getByText(/a contagem de 60 s ainda não começou/)).toBeInTheDocument()
  })

  it('durante a contagem mostra os segundos, a leitura e oferece Manter e Voltar agora', async () => {
    responder(lista([wifi({ tipo: 'contando', servidor: 'Cloudflare', restante_s: 42, lido_confirma: true, volta_para: 'Automático (DHCP)' }, { atual: { rotulo: 'Cloudflare 1.1.1.1 · 1.0.0.1', servidor: 'cloudflare' } })], { em_andamento: WIFI }))
    render(<SecaoDns />)
    expect(await screen.findByRole('timer', { name: '42 segundos restantes' })).toHaveTextContent('Volta ao Automático (DHCP)')
    expect(screen.getByText(/a leitura confirmou/)).toBeInTheDocument()
    expect(screen.getByRole('progressbar', { name: 'Tempo restante' })).toHaveAttribute('aria-valuenow', '42')
    expect(screen.getByText(/O app não testa a rede/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Manter' }))
    await waitFor(() => expect(chamadas('manter_dns')).toHaveLength(1))
    expect(chamadas('manter_dns')[0]?.[1]).toEqual({ adaptador: WIFI })
    fireEvent.click(screen.getByRole('button', { name: 'Voltar agora' }))
    await waitFor(() => expect(chamadas('voltar_dns')).toHaveLength(1))
  })

  it('não deixa manter quando a leitura não confirma a troca', async () => {
    responder(lista([wifi({ tipo: 'contando', servidor: 'Google', restante_s: 30, lido_confirma: false, volta_para: 'Automático (DHCP)' })], { em_andamento: WIFI }))
    render(<SecaoDns />)
    expect(await screen.findByText(/A leitura ainda não confirmou a troca/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Manter' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Voltar agora' })).toBeEnabled()
  })

  it('trava os outros adaptadores durante a troca de um', async () => {
    responder(lista([wifi({ tipo: 'contando', servidor: 'Google', restante_s: 30, lido_confirma: true, volta_para: 'Automático (DHCP)' }), ethernet()], { em_andamento: WIFI }))
    render(<SecaoDns />)
    await screen.findByRole('timer')
    expect(screen.getByText(/Travado: outro adaptador está em troca/)).toBeInTheDocument()
    for (const r of within(screen.getByRole('radiogroup', { name: 'Servidor DNS de Ethernet' })).getAllByRole('radio')) expect(r).toBeDisabled()
  })

  it('Pendente oferece só Desfazer, sem Manter, e o cabeçalho conta o pendente', async () => {
    responder(lista([wifi({ tipo: 'pendente', anterior: 'Automático (DHCP)' }, { atual: { rotulo: 'Cloudflare 1.1.1.1 · 1.0.0.1', servidor: 'cloudflare' } })]))
    render(<SecaoDns />)
    expect(await screen.findByText('1 pendente')).toBeInTheDocument()
    expect(screen.getByText(/O app foi fechado durante a contagem/)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Manter/ })).not.toBeInTheDocument()
    expect(screen.queryByRole('radiogroup')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Desfazer DNS de Wi-Fi' }))
    await waitFor(() => expect(chamadas('desfazer_dns')).toHaveLength(1))
    expect(chamadas('desfazer_dns')[0]?.[1]).toEqual({ adaptador: WIFI })
  })

  it('voltou sozinho não aparece como Pendente e "Tentar de novo" dispensa a mensagem', async () => {
    responder(lista([wifi({ tipo: 'voltou_sozinho', motivo: 'reaberto', anterior: 'Automático (DHCP)' })]))
    render(<SecaoDns />)
    expect(await screen.findByText(/Voltou sozinho ao Automático \(DHCP\)/)).toBeInTheDocument()
    expect(screen.queryByText(/Pendente/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Desfazer/ })).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Tentar de novo: DNS de Wi-Fi' }))
    await waitFor(() => expect(chamadas('dispensar_dns')).toHaveLength(1))
  })

  it('UAC negado diz que nada mudou e mostra o DNS atual', async () => {
    responder(lista([wifi({ tipo: 'negado', atual: 'Automático (DHCP)' })]))
    render(<SecaoDns />)
    expect(await screen.findByText(/Permissão negada. Nada mudou/)).toBeInTheDocument()
    expect(screen.getByText(/O DNS segue Automático \(DHCP\)/)).toBeInTheDocument()
  })

  it('leitura que não bate não diz aplicado e mostra o termo técnico', async () => {
    responder(lista([wifi({ tipo: 'nao_confirmou', esperado: 'Cloudflare 1.1.1.1 · 1.0.0.1', lido: 'Automático (DHCP)', termo: 'Get-DnsClientServerAddress · valor diferente' })]))
    render(<SecaoDns />)
    expect(await screen.findByText(/Não foi possível confirmar a troca/)).toBeInTheDocument()
    expect(screen.getByText(/o app não diz "aplicado"/)).toBeInTheDocument()
    expect(screen.getByText(/Get-DnsClientServerAddress · valor diferente/)).toBeInTheDocument()
    expect(screen.queryByText(/DNS mantido/)).not.toBeInTheDocument()
  })

  it('mantido mostra o valor anterior guardado e o Desfazer pede administrador', async () => {
    responder(lista([wifi({ tipo: 'mantido', anterior: 'Automático (DHCP)' }, { atual: { rotulo: 'Cloudflare 1.1.1.1 · 1.0.0.1', servidor: 'cloudflare' } })]))
    render(<SecaoDns />)
    expect(await screen.findByText(/Mantido e confirmado pela leitura/)).toBeInTheDocument()
    expect(screen.getByText(/Valor anterior guardado: Automático \(DHCP\)/)).toBeInTheDocument()
    expect(screen.getByText('Pede administrador')).toBeInTheDocument()
  })

  it('sem adaptador elegível explica o que conta e deixa verificar de novo', async () => {
    responder(lista([]))
    render(<SecaoDns />)
    expect(await screen.findByText('Nenhum adaptador elegível')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Verificar de novo' }))
    await waitFor(() => expect(chamadas('get_dns')).toHaveLength(2))
  })

  it('fora do Windows diz "só no Windows"', async () => {
    responder(lista([], { disponivel: false, motivo: 'Só no Windows.' }))
    render(<SecaoDns />)
    expect((await screen.findAllByText('Só no Windows')).length).toBeGreaterThan(0)
    expect(screen.queryByRole('radiogroup')).not.toBeInTheDocument()
  })

  it('erro de leitura mostra o motivo e o termo', async () => {
    responder(lista([], { erro: { motivo: 'o Windows não devolveu a lista de adaptadores. Nada foi alterado.', termo: 'Get-DnsClientServerAddress · acesso negado' } }))
    render(<SecaoDns />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Get-DnsClientServerAddress · acesso negado')
  })

  it('resposta em formato inesperado vira erro, não quebra', async () => {
    responder({ qualquer: 'coisa' })
    render(<SecaoDns />)
    expect(await screen.findByRole('alert')).toHaveTextContent('formato inesperado')
  })

  it('adaptador com valor que o app não guarda fica sem escolha', async () => {
    responder(lista([wifi({ tipo: 'livre' }, { atual: null, bloqueio: 'O DNS atual não pode ser guardado para o Desfazer (IPv6). Nada será alterado.' })]))
    render(<SecaoDns />)
    expect(await screen.findByText(/não pode ser guardado para o Desfazer/)).toBeInTheDocument()
    expect(screen.queryByRole('radiogroup')).not.toBeInTheDocument()
  })
})
