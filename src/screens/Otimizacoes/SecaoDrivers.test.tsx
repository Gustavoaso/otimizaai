import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { SecaoDrivers } from './SecaoDrivers'
import type { DriverVisivel, ResultadoDrivers } from '../../hooks/drivers'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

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

  it('link oficial mostra o domínio ao lado do texto, abre em outra janela e só existe onde o Rust mandou', async () => {
    responder({ estado: 'lido', drivers: [NVIDIA, SENSORES] })
    render(<SecaoDrivers />)
    const link = await screen.findByRole('link', { name: /Página oficial da NVIDIA/ })
    expect(link).toHaveTextContent('Página oficial da NVIDIA · nvidia.com')
    expect(link).toHaveAttribute('href', 'https://www.nvidia.com/drivers')
    expect(link).toHaveAttribute('rel', 'noopener noreferrer')
    expect(link).toHaveAttribute('target', '_blank')
    expect(screen.getAllByRole('link')).toHaveLength(1)
    // Sem botão de baixar ou instalar
    expect(screen.queryByRole('button', { name: /baixar|instalar|atualizar/i })).not.toBeInTheDocument()
  })

  it('não mostra link cujo endereço não é HTTPS', async () => {
    responder({ estado: 'lido', drivers: [{ ...NVIDIA, link: { ...NVIDIA.link!, url: 'http://www.nvidia.com/drivers' } }] })
    render(<SecaoDrivers />)
    await screen.findByText('NVIDIA GeForce RTX 4070')
    expect(screen.queryByRole('link')).not.toBeInTheDocument()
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
