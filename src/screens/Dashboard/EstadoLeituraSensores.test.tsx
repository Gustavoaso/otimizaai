import { act, cleanup, render, screen } from '@testing-library/react'
import { vi, describe, it, expect, beforeEach, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { lerEstado, textoErroSensores } from '../../hooks/sensores'
import { EstadoLeituraSensores } from './EstadoLeituraSensores'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

function responder(estado: unknown, plataforma = 'windows') {
  const chamadas: string[] = []
  invokeMock.mockImplementation(async (comando: string) => {
    chamadas.push(comando)
    if (comando === 'get_plataforma') return plataforma
    return estado
  })
  return chamadas
}

async function abrir() {
  render(<EstadoLeituraSensores />)
  await act(() => vi.advanceTimersByTimeAsync(0))
}

describe('EstadoLeituraSensores', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('ligada diz em texto que está ligada e não tem botão', async () => {
    responder({ estado: 'ativo' })
    await abrir()
    expect(screen.getByRole('status')).toHaveTextContent('Leitura de sensores ligada. O app só lê.')
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('ligando mostra o andamento em texto', async () => {
    responder({ estado: 'iniciando' })
    await abrir()
    expect(screen.getByRole('status')).toHaveTextContent('Ligando a leitura de sensores…')
  })

  it('indisponível diz o motivo em texto, sem botão para tentar nem desligar', async () => {
    responder({ estado: 'erro', motivo: 'tarefa_nao_iniciou' })
    await abrir()
    expect(screen.getByRole('status')).toHaveTextContent('Leitura de sensores indisponível: o Windows não iniciou a tarefa de sensores')
    expect(screen.getByRole('status')).toHaveTextContent('conta de usuário padrão')
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('nunca chama comando que liga ou desliga: só lê o estado', async () => {
    const chamadas = responder({ estado: 'ativo' })
    await abrir()
    await act(() => vi.advanceTimersByTimeAsync(4000))
    expect(chamadas).toContain('get_estado_sensores')
    expect(chamadas.filter(c => c !== 'get_estado_sensores' && c !== 'get_plataforma')).toEqual([])
  })

  it('fora do Windows e sem estado ainda não aparece nada', async () => {
    responder({ estado: 'ativo' }, 'macos')
    await abrir()
    expect(screen.queryByRole('status')).toBeNull()
    cleanup()
    responder({ estado: 'inativo' })
    await abrir()
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('resposta fora do contrato vira inativo', () => {
    for (const lixo of [null, undefined, 'ativo', 7, { estado: 'ligado' }, { estado: 'aguardando_uac' }, {}]) {
      expect(lerEstado(lixo)).toEqual({ estado: 'inativo' })
    }
    expect(lerEstado({ estado: 'erro' })).toEqual({ estado: 'erro', motivo: '' })
  })

  it('cada motivo conhecido tem texto próprio e o desconhecido tem texto genérico', () => {
    const motivos = ['auxiliar_ausente', 'fora_do_program_files', 'tarefa_nao_iniciou', 'auxiliar_nao_subiu', 'auxiliar_parou']
    const textos = new Set(motivos.map(textoErroSensores))
    expect(textos.size).toBe(motivos.length)
    expect(textoErroSensores('qualquer_coisa')).toBe('não foi possível iniciar a leitura de sensores.')
  })
})
