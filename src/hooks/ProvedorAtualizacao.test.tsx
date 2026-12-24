import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { check } from '@tauri-apps/plugin-updater'
import { ProvedorAtualizacao } from './ProvedorAtualizacao'
import { INTERVALO_VERIFICACAO_MS, type EventoDownload } from './atualizacao'
import { SecaoAtualizacoes } from '../screens/Configuracoes/SecaoAtualizacoes'
import { AvisoAtualizacao } from '../components/AvisoAtualizacao/AvisoAtualizacao'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('@tauri-apps/api/app', () => ({ getVersion: vi.fn(async () => '0.1.0') }))
vi.mock('@tauri-apps/plugin-updater', () => ({ check: vi.fn() }))

const invokeMock = vi.mocked(invoke)
const checkMock = vi.mocked(check)

interface Simulado {
  plataforma: string
  config: { automatica: boolean; respondido: boolean }
  bloqueio: string | null
}

// Rust simulado com os mesmos nomes e formatos dos commands de atualizacao.rs
function rust(parcial: Partial<Simulado> = {}) {
  const estado: Simulado = { plataforma: 'windows', config: { automatica: false, respondido: true }, bloqueio: null, ...parcial }
  invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
    if (comando === 'get_plataforma') return estado.plataforma
    if (comando === 'get_config_atualizacao') return estado.config
    if (comando === 'salvar_config_atualizacao') {
      estado.config = { automatica: (args as { automatica: boolean }).automatica, respondido: true }
      return estado.config
    }
    if (comando === 'get_bloqueio_atualizacao') return estado.bloqueio
    if (comando === 'reiniciar_app') return undefined
    throw new Error(`comando inesperado: ${comando}`)
  })
  return estado
}

function atualizacaoSimulada(versao = '0.2.0', corpo = 'Notas da versão') {
  return {
    version: versao,
    currentVersion: '0.1.0',
    body: corpo,
    downloadAndInstall: vi.fn(async (aoEvento?: (e: EventoDownload) => void) => {
      aoEvento?.({ event: 'Started', data: { contentLength: 100 } })
      aoEvento?.({ event: 'Progress', data: { chunkLength: 40 } })
    }),
  }
}
const comoUpdate = (u: ReturnType<typeof atualizacaoSimulada>) => u as unknown as Awaited<ReturnType<typeof check>>

const abrir = async () => {
  render(
    <ProvedorAtualizacao>
      <AvisoAtualizacao />
      <SecaoAtualizacoes />
    </ProvedorAtualizacao>,
  )
  await act(() => vi.advanceTimersByTimeAsync(0))
  // A primeira consulta automática sai num timer depois de a escolha carregar
  await act(() => vi.advanceTimersByTimeAsync(0))
}

describe('Atualização (RN29)', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    checkMock.mockReset()
  })
  afterEach(() => {
    cleanup()
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it('por padrão não consulta nada sozinho e pergunta uma vez na primeira abertura', async () => {
    rust({ config: { automatica: false, respondido: false } })
    await abrir()
    expect(checkMock).not.toHaveBeenCalled()
    expect(screen.getByText('Verificar atualizações automaticamente?')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Ativar' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(invokeMock).toHaveBeenCalledWith('salvar_config_atualizacao', { automatica: true })
    expect(screen.queryByText('Verificar atualizações automaticamente?')).not.toBeInTheDocument()
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(checkMock).toHaveBeenCalledTimes(1) // ligou: já consulta
  })

  it('"Agora não" guarda a resposta e não consulta', async () => {
    rust({ config: { automatica: false, respondido: false } })
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: 'Agora não' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(invokeMock).toHaveBeenCalledWith('salvar_config_atualizacao', { automatica: false })
    expect(checkMock).not.toHaveBeenCalled()
  })

  it('ligada: consulta ao abrir e a cada 6 h, sem baixar nada', async () => {
    rust({ config: { automatica: true, respondido: true } })
    checkMock.mockResolvedValue(null)
    await abrir()
    expect(checkMock).toHaveBeenCalledTimes(1)
    await act(() => vi.advanceTimersByTimeAsync(INTERVALO_VERIFICACAO_MS))
    expect(checkMock).toHaveBeenCalledTimes(2)
    expect(screen.getByText('Você está na versão mais recente.')).toBeInTheDocument()
  })

  it('"Verificar agora" funciona mesmo com a checagem automática desligada', async () => {
    rust()
    const u = atualizacaoSimulada()
    checkMock.mockResolvedValue(comoUpdate(u))
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByText('0.2.0')).toBeInTheDocument()
    expect(screen.getByText('Notas da versão')).toBeInTheDocument()
    expect(u.downloadAndInstall).not.toHaveBeenCalled() // nunca instala sem clique
  })

  it('versão igual ou menor que a atual não vira atualização', async () => {
    rust()
    checkMock.mockResolvedValue(comoUpdate(atualizacaoSimulada('0.1.0')))
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByText('Você está na versão mais recente.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Baixar e instalar' })).not.toBeInTheDocument()
  })

  it('baixar e instalar mostra o progresso, termina em "Reiniciar para concluir" e reinicia pelo Rust', async () => {
    rust()
    const u = atualizacaoSimulada()
    checkMock.mockResolvedValue(comoUpdate(u))
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    fireEvent.click(screen.getByRole('button', { name: 'Baixar e instalar' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(u.downloadAndInstall).toHaveBeenCalledTimes(1)
    expect(screen.getByRole('button', { name: 'Reiniciar para concluir' })).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Reiniciar para concluir' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(invokeMock).toHaveBeenCalledWith('reiniciar_app')
  })

  it('mostra a porcentagem em texto durante o download', async () => {
    rust()
    const u = atualizacaoSimulada()
    u.downloadAndInstall.mockImplementation(async (aoEvento) => {
      aoEvento?.({ event: 'Started', data: { contentLength: 100 } })
      aoEvento?.({ event: 'Progress', data: { chunkLength: 40 } })
      await new Promise(() => {}) // fica baixando
    })
    checkMock.mockResolvedValue(comoUpdate(u))
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    fireEvent.click(screen.getByRole('button', { name: 'Baixar e instalar' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByText(/40%/)).toBeInTheDocument()
    expect(screen.getByRole('progressbar', { name: 'Progresso do download' })).toHaveValue(40)
  })

  it('com operação em andamento não baixa nem instala e pede para esperar', async () => {
    rust({ bloqueio: 'Há uma limpeza de disco em andamento. Espere terminar e tente de novo.' })
    const u = atualizacaoSimulada()
    checkMock.mockResolvedValue(comoUpdate(u))
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    fireEvent.click(screen.getByRole('button', { name: 'Baixar e instalar' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(u.downloadAndInstall).not.toHaveBeenCalled()
    expect(screen.getByRole('alert')).toHaveTextContent('limpeza de disco em andamento')
    expect(screen.getByRole('button', { name: 'Baixar e instalar' })).toBeInTheDocument()
  })

  it('erro de rede vira texto claro e o app segue usável', async () => {
    rust()
    checkMock.mockRejectedValue('error sending request for url (https://github.com/...)')
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('alert')).toHaveTextContent('Sem conexão com o GitHub')
    expect(screen.getByRole('button', { name: /Verificar agora/ })).toBeEnabled()
  })

  it('erro de assinatura na instalação volta a "disponível", sem instalar', async () => {
    rust()
    const u = atualizacaoSimulada()
    u.downloadAndInstall.mockRejectedValue(new Error('signature verification failed'))
    checkMock.mockResolvedValue(comoUpdate(u))
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    fireEvent.click(screen.getByRole('button', { name: 'Baixar e instalar' }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('alert')).toHaveTextContent('assinatura')
    expect(screen.getByRole('button', { name: 'Baixar e instalar' })).toBeInTheDocument()
  })

  it('falha numa nova checagem não apaga a versão já achada', async () => {
    rust()
    checkMock.mockResolvedValueOnce(comoUpdate(atualizacaoSimulada())).mockRejectedValueOnce('network down')
    await abrir()
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    fireEvent.click(screen.getByRole('button', { name: /Verificar agora/ }))
    await act(() => vi.advanceTimersByTimeAsync(0))
    expect(screen.getByRole('alert')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Baixar e instalar' })).toBeInTheDocument()
  })

  it('fora do Windows diz que não há atualização automática e não consulta', async () => {
    rust({ plataforma: 'macos', config: { automatica: true, respondido: false } })
    await abrir()
    expect(screen.getByText('Atualização automática indisponível neste sistema')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Verificar agora/ })).not.toBeInTheDocument()
    expect(screen.queryByText('Verificar atualizações automaticamente?')).not.toBeInTheDocument()
    expect(checkMock).not.toHaveBeenCalled()
  })

  it('mostra a versão atual', async () => {
    rust()
    await abrir()
    expect(screen.getByText('0.1.0')).toBeInTheDocument()
  })
})
