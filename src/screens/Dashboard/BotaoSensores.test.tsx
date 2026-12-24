import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { lerEstado } from '../../hooks/sensores'
import { BotaoSensores } from './BotaoSensores'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

function responder(estado: unknown, plataforma = 'windows') {
  const chamadas: string[] = []
  invokeMock.mockImplementation(async (comando: string) => {
    chamadas.push(comando)
    if (comando === 'get_plataforma') return plataforma
    if (comando === 'ativar_sensores') return { estado: 'aguardando_uac' }
    if (comando === 'desativar_sensores') return { estado: 'inativo' }
    return estado
  })
  return chamadas
}

async function abrir() {
  render(<BotaoSensores />)
  await act(() => vi.advanceTimersByTimeAsync(0))
}

describe('BotaoSensores', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('inativo mostra o botão e a nota do mockup', async () => {
    responder({ estado: 'inativo' })
    await abrir()
    expect(screen.getByRole('button', { name: 'Ativar leitura de sensores' })).toBeEnabled()
    expect(screen.getByText('Pede permissão ao sistema. Nada é alterado.')).toBeInTheDocument()
  })

  it('fora do Windows não aparece', async () => {
    responder({ estado: 'inativo' }, 'macos')
    await abrir()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('o clique só avisa do driver; o UAC (ativar_sensores) só vem depois de Continuar', async () => {
    const chamadas = responder({ estado: 'inativo' })
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: 'Ativar leitura de sensores' }))
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Um driver de sensores será carregado')
    expect(chamadas).not.toContain('ativar_sensores')
    fireEvent.click(screen.getByRole('button', { name: 'Continuar e pedir permissão' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(chamadas).toContain('ativar_sensores')
    expect(screen.getByRole('button', { name: 'Aguardando a permissão do Windows…' })).toBeDisabled()
  })

  it('Cancelar no aviso não pede nada ao sistema', async () => {
    const chamadas = responder({ estado: 'inativo' })
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: 'Ativar leitura de sensores' }))
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar' }))
    expect(chamadas).not.toContain('ativar_sensores')
    expect(screen.getByRole('button', { name: 'Ativar leitura de sensores' })).toBeInTheDocument()
  })

  it('ativo diz em texto que está ativo e desativa pelo botão', async () => {
    const chamadas = responder({ estado: 'ativo' })
    await abrir()
    expect(screen.getByRole('status')).toHaveTextContent('Leitura de sensores ativa')
    fireEvent.click(screen.getByRole('button', { name: 'Desativar leitura de sensores' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(chamadas).toContain('desativar_sensores')
    expect(screen.getByRole('button', { name: 'Ativar leitura de sensores' })).toBeInTheDocument()
  })

  it('recusado e erro dizem o motivo em texto', async () => {
    responder({ estado: 'recusado' })
    await abrir()
    expect(screen.getByRole('status')).toHaveTextContent('Permissão recusada. Nada mudou.')
    cleanup()
    responder({ estado: 'erro', motivo: 'sensores_nao_abriram' })
    await abrir()
    expect(screen.getByRole('status')).toHaveTextContent('o driver de sensores não carregou neste computador')
  })

  it('resposta fora do contrato vira inativo', () => {
    for (const lixo of [null, undefined, 'ativo', 7, { estado: 'ligado' }, {}]) expect(lerEstado(lixo)).toEqual({ estado: 'inativo' })
    expect(lerEstado({ estado: 'erro' })).toEqual({ estado: 'erro', motivo: '' })
  })
})
