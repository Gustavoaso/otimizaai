import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { openUrl } from '@tauri-apps/plugin-opener'
import capacidade from '../../../src-tauri/capabilities/default.json'
import { SecaoDrivers } from './SecaoDrivers'
import { HOSTS_OFICIAIS, podeAbrirNoNavegador, type DriverVisivel, type ResultadoDrivers } from '../../hooks/drivers'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const openUrlMock = vi.mocked(openUrl)

const NVIDIA: DriverVisivel = {
  nome: 'NVIDIA GeForce RTX 4070',
  fabricante: 'NVIDIA',
  versao: '560.94',
  data: '2026-10-21',
  assinado: true,
  categoria: 'video',
  link: { rotulo: 'Página oficial da NVIDIA', dominio: 'nvidia.com', url: 'https://www.nvidia.com/drivers' },
}
const SENSORES: DriverVisivel = {
  nome: 'Monitor de sensores da placa-mãe',
  fabricante: null,
  versao: '1.0.0.3',
  data: '2022-02-11',
  assinado: false,
  categoria: 'outro',
  link: null,
}

function responder(...respostas: unknown[]) {
  const fila = [...respostas]
  invokeMock.mockImplementation(async () => {
    const r = fila.length > 1 ? fila.shift() : fila[0]
    if (r instanceof Error) throw r
    return r
  })
}

describe('SecaoDrivers (RN24c.1)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('mostra "Lendo" enquanto espera a leitura', () => {
    invokeMock.mockReturnValue(new Promise(() => {}))
    render(<SecaoDrivers />)
    expect(screen.getByRole('status')).toHaveTextContent('Lendo os drivers instalados...')
    expect(invokeMock).toHaveBeenCalledWith('get_drivers')
  })

  it('lista versão, data, fabricante e assinatura, com texto e não só cor', async () => {
    const lido: ResultadoDrivers = { estado: 'lido', drivers: [NVIDIA, SENSORES] }
    responder(lido)
    render(<SecaoDrivers />)
    const linhaNvidia = (await screen.findByText('NVIDIA GeForce RTX 4070')).closest('tr') as HTMLElement
    expect(within(linhaNvidia).getByText('560.94')).toBeInTheDocument()
    expect(within(linhaNvidia).getByText('21/10/2026')).toBeInTheDocument()
    expect(within(linhaNvidia).getByText('Assinado')).toBeInTheDocument()
    const linhaSensores = screen.getByText('Monitor de sensores da placa-mãe').closest('tr') as HTMLElement
    expect(within(linhaSensores).getByText('Não assinado')).toBeInTheDocument()
    expect(within(linhaSensores).getByText('Fabricante não informado')).toBeInTheDocument()
    expect(screen.getByText('2 lidos')).toBeInTheDocument()
    expect(screen.getByText('Só leitura')).toBeInTheDocument()
  })

  it('endereço oficial aparece como texto com domínio, sem link externo, e só onde o Rust mandou', async () => {
    responder({ estado: 'lido', drivers: [NVIDIA, SENSORES] })
    render(<SecaoDrivers />)
    expect(await screen.findByText(/Página oficial da NVIDIA/)).toHaveTextContent('Página oficial da NVIDIA · nvidia.com')
    expect(screen.getByText('https://www.nvidia.com/drivers')).toBeInTheDocument()
    expect(screen.queryByRole('link')).not.toBeInTheDocument()
    expect(screen.getAllByRole('button', { name: 'Copiar endereço' })).toHaveLength(1)
    expect(screen.getByText(/O app abre a página oficial no navegador/)).toBeInTheDocument()
    // Sem botão de baixar ou instalar
    expect(screen.queryByRole('button', { name: /baixar|instalar|atualizar/i })).not.toBeInTheDocument()
  })

  it('Abrir no navegador abre o endereço oficial pelo opener', async () => {
    openUrlMock.mockResolvedValue(undefined)
    responder({ estado: 'lido', drivers: [NVIDIA] })
    render(<SecaoDrivers />)
    fireEvent.click(await screen.findByRole('button', { name: 'Abrir no navegador' }))
    expect(openUrlMock).toHaveBeenCalledTimes(1)
    expect(openUrlMock).toHaveBeenCalledWith('https://www.nvidia.com/drivers')
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('domínio fora da lista não abre e mostra mensagem em português', async () => {
    responder({ estado: 'lido', drivers: [{ ...NVIDIA, link: { ...NVIDIA.link!, url: 'https://www.evil.com/nvidia' } }] })
    render(<SecaoDrivers />)
    fireEvent.click(await screen.findByRole('button', { name: 'Abrir no navegador' }))
    expect(openUrlMock).not.toHaveBeenCalled()
    expect(await screen.findByRole('alert')).toHaveTextContent('não está na lista de páginas oficiais')
    expect(screen.getByRole('button', { name: 'Copiar endereço' })).toBeInTheDocument()
  })

  it('se o opener falhar, avisa e o Copiar continua disponível', async () => {
    openUrlMock.mockRejectedValue(new Error('negado'))
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    responder({ estado: 'lido', drivers: [NVIDIA] })
    render(<SecaoDrivers />)
    fireEvent.click(await screen.findByRole('button', { name: 'Abrir no navegador' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível abrir o navegador')
    fireEvent.click(screen.getByRole('button', { name: 'Copiar endereço' }))
    expect(writeText).toHaveBeenCalledWith('https://www.nvidia.com/drivers')
  })

  it('copiar endereço usa a área de transferência e avisa "Copiado"', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    responder({ estado: 'lido', drivers: [NVIDIA] })
    render(<SecaoDrivers />)
    fireEvent.click(await screen.findByRole('button', { name: 'Copiar endereço' }))
    expect(writeText).toHaveBeenCalledWith('https://www.nvidia.com/drivers')
    expect(await screen.findByText('Copiado')).toBeInTheDocument()
  })

  it('se copiar falhar, avisa e o endereço continua visível para selecionar', async () => {
    const writeText = vi.fn().mockRejectedValue(new Error('negado'))
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    responder({ estado: 'lido', drivers: [NVIDIA] })
    render(<SecaoDrivers />)
    fireEvent.click(await screen.findByRole('button', { name: 'Copiar endereço' }))
    expect(await screen.findByText(/Não foi possível copiar/)).toBeInTheDocument()
    expect(screen.getByText('https://www.nvidia.com/drivers')).toBeInTheDocument()
  })

  it('driver com campo fora do formato vira erro de leitura', async () => {
    responder({ estado: 'lido', drivers: [{ ...NVIDIA, versao: 560 }] })
    render(<SecaoDrivers />)
    expect(await screen.findByRole('alert')).toHaveTextContent('formato inesperado')
  })

  it('não mostra link cujo endereço não é HTTPS', async () => {
    responder({ estado: 'lido', drivers: [{ ...NVIDIA, link: { ...NVIDIA.link!, url: 'http://www.nvidia.com/drivers' } }] })
    render(<SecaoDrivers />)
    await screen.findByText('NVIDIA GeForce RTX 4070')
    expect(screen.queryByRole('button', { name: 'Copiar endereço' })).not.toBeInTheDocument()
    expect(screen.queryByText('http://www.nvidia.com/drivers')).not.toBeInTheDocument()
  })

  it('assinatura não informada aparece com texto próprio', async () => {
    responder({ estado: 'lido', drivers: [{ ...SENSORES, assinado: null }] })
    render(<SecaoDrivers />)
    expect(await screen.findByText('Não informado')).toBeInTheDocument()
  })

  it('vazio: diz que a consulta funcionou, não é erro, e deixa ler de novo', async () => {
    responder({ estado: 'lido', drivers: [] }, { estado: 'lido', drivers: [NVIDIA] })
    render(<SecaoDrivers />)
    expect(await screen.findByText('Nenhum driver listado')).toBeInTheDocument()
    expect(screen.getByText(/Isto não é erro de leitura/)).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Ler de novo' }))
    expect(await screen.findByText('NVIDIA GeForce RTX 4070')).toBeInTheDocument()
    expect(invokeMock).toHaveBeenCalledTimes(2)
  })

  it('erro de leitura: motivo legível, termo técnico e Tentar de novo', async () => {
    responder(
      { estado: 'erro', motivo: 'o serviço de gerenciamento do Windows (WMI) não respondeu em 10 s. Nada foi alterado.', termo: 'Win32_PnPSignedDriver · tempo esgotado' },
      { estado: 'lido', drivers: [NVIDIA] },
    )
    render(<SecaoDrivers />)
    const alerta = await screen.findByRole('alert')
    expect(alerta).toHaveTextContent('Não foi possível ler os drivers')
    expect(alerta).toHaveTextContent('Erro de leitura')
    expect(alerta).toHaveTextContent('Motivo: o serviço de gerenciamento do Windows (WMI) não respondeu em 10 s.')
    expect(alerta).toHaveTextContent('Win32_PnPSignedDriver · tempo esgotado')
    fireEvent.click(screen.getByRole('button', { name: /Tentar de novo/ }))
    expect(await screen.findByText('NVIDIA GeForce RTX 4070')).toBeInTheDocument()
  })

  it('command que falha ou resposta fora do formato também viram erro de leitura', async () => {
    responder(new Error('quebrou'))
    render(<SecaoDrivers />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível ler os drivers')
    cleanup()
    responder({ estado: 'qualquer' })
    render(<SecaoDrivers />)
    expect(await screen.findByRole('alert')).toHaveTextContent('formato inesperado')
    cleanup()
    responder(undefined)
    render(<SecaoDrivers />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível ler os drivers')
  })

  it('fora do Windows mostra só "Só no Windows", sem lista nem botão', async () => {
    responder({ estado: 'so_windows' })
    render(<SecaoDrivers />)
    expect(await screen.findByText('Só no Windows', { selector: 'b' })).toBeInTheDocument()
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })
})

describe('podeAbrirNoNavegador (RN10)', () => {
  it('aceita só HTTPS nos hosts da lista fechada', () => {
    expect(podeAbrirNoNavegador('https://www.nvidia.com/drivers')).toBe(true)
    expect(podeAbrirNoNavegador('https://www.intel.com/content/www/us/en/download-center/home.html')).toBe(true)
  })

  it('recusa HTTP, outro domínio, truque de host, porta, credencial, arquivo e texto inválido', () => {
    for (const url of [
      'http://www.nvidia.com/drivers',
      'https://www.evil.com/nvidia.com',
      'https://www.nvidia.com.evil.com/drivers',
      'https://evil.com/?u=https://www.nvidia.com/',
      'https://www.nvidia.com@evil.com/',
      'https://user:senha@www.nvidia.com/',
      'https://www.nvidia.com:8443/',
      'file:///C:/Windows/System32/cmd.exe',
      'C:\\Windows\\notepad.exe',
      'javascript:alert(1)',
      '',
    ]) {
      expect(podeAbrirNoNavegador(url), url).toBe(false)
    }
  })

  it('a lista da tela é a mesma da permissão do Tauri e não há permissão ampla', () => {
    const permissoes = capacidade.permissions
    expect(JSON.stringify(permissoes)).not.toMatch(/opener:default|open-path|reveal/)
    const abrir = permissoes.find(p => typeof p === 'object' && p.identifier === 'opener:allow-open-url')
    const urls = typeof abrir === 'object' && 'allow' in abrir ? abrir.allow.map(a => a.url) : []
    expect([...urls].sort()).toEqual(HOSTS_OFICIAIS.map(h => `https://${h}/*`).sort())
  })
})
