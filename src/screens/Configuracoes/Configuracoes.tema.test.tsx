import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorTema } from '../../hooks/ProvedorTema'
import { Configuracoes } from './Configuracoes'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

function abrir(guardado: string, recusa?: string) {
  invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
    if (comando === 'get_tema') return guardado
    if (comando === 'salvar_tema') {
      if (recusa) throw recusa
      return (args as { tema: string }).tema
    }
    throw new Error(`comando inesperado: ${comando}`)
  })
  render(
    <ProvedorTema>
      <Configuracoes />
    </ProvedorTema>,
  )
}

const opcao = (nome: string) => screen.getByRole('radio', { name: nome })

describe('Configurações — seletor de tema (RN19)', () => {
  afterEach(() => {
    cleanup()
    vi.clearAllMocks()
    delete document.documentElement.dataset.tema
  })

  it('oferece Escuro, Claro e Sistema, com a escolha guardada marcada', async () => {
    abrir('sistema')
    await waitFor(() => expect(opcao('Sistema')).toBeChecked())
    expect(opcao('Escuro')).not.toBeChecked()
    expect(opcao('Claro')).not.toBeChecked()
  })

  it('escolher Claro grava, marca a opção e aplica o tema na página', async () => {
    abrir('escuro')
    await waitFor(() => expect(opcao('Escuro')).toBeChecked())
    fireEvent.click(opcao('Claro'))

    await waitFor(() => expect(opcao('Claro')).toBeChecked())
    expect(invokeMock).toHaveBeenCalledWith('salvar_tema', { tema: 'claro' })
    await waitFor(() => expect(document.documentElement.dataset.tema).toBe('claro'))
  })

  it('a opção ativa mostra um símbolo de check, não só a cor (RN13)', async () => {
    abrir('claro')
    await waitFor(() => expect(opcao('Claro')).toBeChecked())
    expect(opcao('Claro').querySelectorAll('svg')).toHaveLength(2)
    expect(opcao('Escuro').querySelectorAll('svg')).toHaveLength(1)
  })

  it('se o Rust recusar, mostra o motivo e mantém a escolha anterior', async () => {
    abrir('escuro', 'Não foi possível guardar o tema (disco cheio).')
    await waitFor(() => expect(opcao('Escuro')).toBeChecked())
    fireEvent.click(opcao('Claro'))

    expect(await screen.findByRole('alert')).toHaveTextContent('disco cheio')
    expect(opcao('Escuro')).toBeChecked()
  })
})
