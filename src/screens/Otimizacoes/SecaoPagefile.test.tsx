import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { SecaoPagefile } from './SecaoPagefile'
import type { ResultadoPagefile } from '../../hooks/pagefile'
import { formatarGb, resultadoValido } from '../../hooks/pagefile'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

const GERENCIADO: ResultadoPagefile = { estado: 'lido', pagefile: { tamanho_mb: 8192, pico_mb: 3482, gerenciado: true, percentual_pico: 42 } }
const FIXO: ResultadoPagefile = { estado: 'lido', pagefile: { tamanho_mb: 4096, pico_mb: 4000, gerenciado: false, percentual_pico: 97 } }

describe('SecaoPagefile (RN24c.3)', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(cleanup)

  it('mostra "Lendo" enquanto espera a leitura', () => {
    invokeMock.mockReturnValue(new Promise(() => {}))
    render(<SecaoPagefile />)
    expect(screen.getByRole('status')).toHaveTextContent('Lendo o arquivo de paginação...')
    expect(invokeMock).toHaveBeenCalledWith('get_pagefile')
  })

  it('gerenciado pelo sistema: tamanho, pico e "Sim, pelo sistema" em texto', async () => {
    invokeMock.mockResolvedValue(GERENCIADO)
    render(<SecaoPagefile />)
    expect(await screen.findByText('Sim, pelo sistema')).toBeInTheDocument()
    expect(screen.getByText('Tamanho atual')).toBeInTheDocument()
    expect(screen.getByText('8,0')).toBeInTheDocument()
    expect(screen.getByText('3,4')).toBeInTheDocument()
    expect(screen.getByText('42%')).toBeInTheDocument()
    expect(screen.getByText(/desde a última inicialização do Windows/)).toBeInTheDocument()
    expect(screen.getByText('Só leitura')).toBeInTheDocument()
    expect(screen.getByText(/A troca de tamanho não está disponível nesta versão/)).toBeInTheDocument()
  })

  it('tamanho fixo: "Não, tamanho fixo" e pico perto do limite', async () => {
    invokeMock.mockResolvedValue(FIXO)
    render(<SecaoPagefile />)
    expect(await screen.findByText('Não, tamanho fixo')).toBeInTheDocument()
    expect(screen.getByText('97%')).toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('sem arquivo de paginação: diz isso e não mostra percentual', async () => {
    invokeMock.mockResolvedValue({ estado: 'lido', pagefile: { tamanho_mb: 0, pico_mb: 0, gerenciado: null, percentual_pico: null } })
    render(<SecaoPagefile />)
    expect(await screen.findByText('O Windows não informou nenhum arquivo de paginação.')).toBeInTheDocument()
    expect(screen.getByText('Não informado')).toBeInTheDocument()
  })

  it('erro de leitura: motivo, termo técnico e "Tentar de novo" que lê outra vez', async () => {
    const erro: ResultadoPagefile = { estado: 'erro', motivo: 'o serviço de gerenciamento do Windows (WMI) devolveu erro. Nada foi alterado.', termo: 'Win32_PageFileUsage · acesso negado' }
    invokeMock.mockResolvedValueOnce(erro).mockResolvedValueOnce(GERENCIADO)
    render(<SecaoPagefile />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Não foi possível ler o pagefile')
    expect(screen.getByText('Erro de leitura')).toBeInTheDocument()
    expect(screen.getByText(/Motivo: o serviço de gerenciamento/)).toBeInTheDocument()
    expect(screen.getByText('Win32_PageFileUsage · acesso negado')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Tentar de novo' }))
    expect(await screen.findByText('Sim, pelo sistema')).toBeInTheDocument()
    expect(invokeMock).toHaveBeenCalledTimes(2)
  })

  it('falha do command e resposta em formato inesperado também viram erro de leitura', async () => {
    invokeMock.mockRejectedValueOnce(new Error('x'))
    const { unmount } = render(<SecaoPagefile />)
    expect(await screen.findByRole('alert')).toHaveTextContent('A leitura parou de forma inesperada.')
    unmount()
    invokeMock.mockResolvedValueOnce({ estado: 'lido', pagefile: { tamanho_mb: 'x' } })
    render(<SecaoPagefile />)
    expect(await screen.findByRole('alert')).toHaveTextContent('formato inesperado')
  })

  it('fora do Windows: só "Só no Windows", sem dados nem botão', async () => {
    invokeMock.mockResolvedValue({ estado: 'so_windows' })
    render(<SecaoPagefile />)
    expect((await screen.findAllByText('Só no Windows')).length).toBeGreaterThan(0)
    expect(screen.queryByText('Tamanho atual')).not.toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })
})

describe('hooks/pagefile', () => {
  it('formata MB em GB com vírgula', () => {
    expect(formatarGb(8192)).toBe('8,0')
    expect(formatarGb(3482)).toBe('3,4')
    expect(formatarGb(0)).toBe('0,0')
  })

  it('recusa o que não é resultado válido', () => {
    for (const ruim of [null, undefined, 'x', 3, {}, { estado: 'lido' }, { estado: 'erro', motivo: 'a' }, { estado: 'lido', pagefile: { tamanho_mb: 1, pico_mb: 1, gerenciado: 'sim', percentual_pico: 1 } }]) {
      expect(resultadoValido(ruim)).toBe(false)
    }
    expect(resultadoValido(GERENCIADO)).toBe(true)
    expect(resultadoValido({ estado: 'so_windows' })).toBe(true)
  })
})
