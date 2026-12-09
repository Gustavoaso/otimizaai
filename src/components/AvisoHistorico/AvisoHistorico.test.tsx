import { describe, it, expect, vi, afterEach } from 'vitest'
import { render, screen, cleanup } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { AvisoHistorico } from './AvisoHistorico'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

describe('AvisoHistorico', () => {
  it('mostra a mensagem do Rust com texto e símbolo, não só cor', async () => {
    invokeMock.mockResolvedValue('Não foi possível abrir o histórico em /x.')
    render(<AvisoHistorico />)
    const alerta = await screen.findByRole('alert')
    expect(alerta).toHaveTextContent('Histórico indisponível.')
    expect(alerta).toHaveTextContent('Não foi possível abrir o histórico em /x.')
    expect(invokeMock).toHaveBeenCalledWith('get_aviso_historico')
  })

  it.each([null, undefined, 42])('não mostra nada quando a resposta é %s', async (resposta) => {
    invokeMock.mockResolvedValue(resposta)
    render(<AvisoHistorico />)
    await vi.waitFor(() => expect(invokeMock).toHaveBeenCalled())
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('não mostra nada se a consulta falhar', async () => {
    invokeMock.mockRejectedValue('sem IPC')
    render(<AvisoHistorico />)
    await vi.waitFor(() => expect(invokeMock).toHaveBeenCalled())
    expect(screen.queryByRole('alert')).toBeNull()
  })
})
