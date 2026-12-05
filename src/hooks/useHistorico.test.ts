import { vi, describe, it, expect, beforeEach } from 'vitest'
import * as tauriCore from '@tauri-apps/api/core'
import { getHistorico, registrarMetrica } from './useHistorico'

// vi.mock é hoistado — não pode referenciar variáveis declaradas antes
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}))

const invokeMock = vi.mocked(tauriCore.invoke)

describe('useHistorico', () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  describe('getHistorico', () => {
    it('retorna lista de pontos quando invoke resolve', async () => {
      invokeMock.mockResolvedValueOnce([{ timestamp: 1700000000, valor: 72.5 }])
      const pontos = await getHistorico('cpu_uso', 3600)
      expect(pontos).toHaveLength(1)
      const ponto = pontos[0]
      expect(ponto).toBeDefined()
      expect(ponto?.timestamp).toBe(1700000000)
      expect(ponto?.valor).toBe(72.5)
      expect(invokeMock).toHaveBeenCalledWith('get_historico', {
        tipo: 'cpu_uso',
        // Tauri 2 converte os argumentos do command para camelCase
        ultimosSegundos: 3600,
      })
    })

    it('retorna array vazio quando invoke rejeita', async () => {
      invokeMock.mockRejectedValueOnce(new Error('Tauri não disponível'))
      const pontos = await getHistorico('cpu_uso', 3600)
      expect(pontos).toEqual([])
    })
  })

  describe('registrarMetrica', () => {
    it('não lança exceção quando invoke resolve', async () => {
      invokeMock.mockResolvedValueOnce(undefined)
      await expect(registrarMetrica('cpu_uso', 72.5)).resolves.toBeUndefined()
      expect(invokeMock).toHaveBeenCalledWith('registrar_metrica', {
        tipo: 'cpu_uso',
        valor: 72.5,
      })
    })

    it('não lança exceção quando invoke rejeita', async () => {
      invokeMock.mockRejectedValueOnce(new Error('Tauri não disponível'))
      await expect(registrarMetrica('cpu_uso', 72.5)).resolves.toBeUndefined()
    })
  })
})
