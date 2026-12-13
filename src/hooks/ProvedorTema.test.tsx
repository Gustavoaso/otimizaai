import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach, beforeEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorTema } from './ProvedorTema'
import { resolverTema, useTema } from './tema'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

// Computador simulado: `claro` é o prefers-color-scheme atual; `mudar` dispara o evento do sistema
function computador(claro: boolean) {
  const ouvintes = new Set<(e: MediaQueryListEvent) => void>()
  const estado = { claro }
  vi.stubGlobal('matchMedia', () => ({
    get matches() {
      return estado.claro
    },
    addEventListener: (_: string, f: (e: MediaQueryListEvent) => void) => ouvintes.add(f),
    removeEventListener: (_: string, f: (e: MediaQueryListEvent) => void) => ouvintes.delete(f),
  }))
  return (novoClaro: boolean) => {
    estado.claro = novoClaro
    act(() => ouvintes.forEach((f) => f({ matches: novoClaro } as MediaQueryListEvent)))
  }
}

// Rust simulado: guarda o que recebe, como get_tema/salvar_tema reais
function rustSimulado(guardado: unknown, recusa?: string) {
  const estado = { guardado }
  invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
    if (comando === 'get_tema') return estado.guardado
    if (comando === 'salvar_tema') {
      if (recusa) throw recusa
      estado.guardado = (args as { tema: string }).tema
      return estado.guardado
    }
    throw new Error(`comando inesperado: ${comando}`)
  })
  return estado
}

function Sonda() {
  const { escolha, aplicado, salvar } = useTema()
  return (
    <>
      <p>
        escolha={escolha} aplicado={aplicado}
      </p>
      <button onClick={() => void salvar('claro')}>claro</button>
      <button onClick={() => void salvar('sistema')}>sistema</button>
    </>
  )
}

const abrir = () =>
  render(
    <ProvedorTema>
      <Sonda />
    </ProvedorTema>,
  )

const aplicadoNaPagina = () => document.documentElement.dataset.tema

describe('resolverTema', () => {
  it('Sistema segue o computador; Claro e Escuro ignoram o computador', () => {
    expect(resolverTema('sistema', true)).toBe('claro')
    expect(resolverTema('sistema', false)).toBe('escuro')
    expect(resolverTema('claro', false)).toBe('claro')
    expect(resolverTema('escuro', true)).toBe('escuro')
  })
})

describe('ProvedorTema', () => {
  beforeEach(() => {
    computador(false)
  })
  afterEach(() => {
    cleanup()
    vi.unstubAllGlobals()
    vi.clearAllMocks()
    delete document.documentElement.dataset.tema
  })

  it('sem nada guardado abre no escuro', async () => {
    rustSimulado(null)
    abrir()
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith('get_tema'))
    expect(screen.getByText('escolha=escuro aplicado=escuro')).toBeInTheDocument()
    expect(aplicadoNaPagina()).toBe('escuro')
  })

  it('a escolha guardada vale ao reabrir o app', async () => {
    const rust = rustSimulado('claro')
    const primeira = abrir()
    await screen.findByText('escolha=claro aplicado=claro')
    await waitFor(() => expect(aplicadoNaPagina()).toBe('claro'))
    primeira.unmount()
    delete document.documentElement.dataset.tema

    rust.guardado = 'claro'
    abrir()
    await screen.findByText('escolha=claro aplicado=claro')
  })

  it('trocar o tema grava no Rust e muda a página', async () => {
    const rust = rustSimulado('escuro')
    abrir()
    await screen.findByText('escolha=escuro aplicado=escuro')
    fireEvent.click(screen.getByRole('button', { name: 'claro' }))
    await screen.findByText('escolha=claro aplicado=claro')
    expect(invokeMock).toHaveBeenCalledWith('salvar_tema', { tema: 'claro' })
    expect(rust.guardado).toBe('claro')
    expect(aplicadoNaPagina()).toBe('claro')
  })

  it('Sistema acompanha o computador, inclusive quando ele muda', async () => {
    const mudarComputador = computador(true)
    rustSimulado('sistema')
    abrir()
    await screen.findByText('escolha=sistema aplicado=claro')
    expect(aplicadoNaPagina()).toBe('claro')
    mudarComputador(false)
    expect(screen.getByText('escolha=sistema aplicado=escuro')).toBeInTheDocument()
    expect(aplicadoNaPagina()).toBe('escuro')
  })

  it('com a escolha Claro, o computador mudar não troca o tema', async () => {
    const mudarComputador = computador(false)
    rustSimulado('claro')
    abrir()
    await screen.findByText('escolha=claro aplicado=claro')
    mudarComputador(true)
    mudarComputador(false)
    expect(aplicadoNaPagina()).toBe('claro')
  })

  it('valor desconhecido vindo do Rust é ignorado e fica o escuro', async () => {
    rustSimulado('roxo')
    abrir()
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith('get_tema'))
    expect(screen.getByText('escolha=escuro aplicado=escuro')).toBeInTheDocument()
  })

  it('se o Rust recusar, o tema em vigor não muda', async () => {
    rustSimulado('escuro', 'Não foi possível guardar o tema (disco cheio).')
    abrir()
    await screen.findByText('escolha=escuro aplicado=escuro')
    fireEvent.click(screen.getByRole('button', { name: 'sistema' }))
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith('salvar_tema', { tema: 'sistema' }))
    expect(screen.getByText('escolha=escuro aplicado=escuro')).toBeInTheDocument()
  })
})
