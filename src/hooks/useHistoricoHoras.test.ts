import { vi, describe, it, expect, beforeEach } from 'vitest'
import * as tauriCore from '@tauri-apps/api/core'
import { consultarHistoricoHoras } from './useHistoricoHoras'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(tauriCore.invoke)

describe('consultarHistoricoHoras', () => {
  beforeEach(() => vi.clearAllMocks())

  it('chama get_historico_horas só com o tipo e devolve as horas', async () => {
    const horas = [{ hora: 1700000000, media: 40, minimo: 0, maximo: 90, amostras: 3600, incompleta: false }]
    invokeMock.mockResolvedValueOnce(horas)
    await expect(consultarHistoricoHoras('cpu_uso')).resolves.toEqual(horas)
    expect(invokeMock).toHaveBeenCalledWith('get_historico_horas', { tipo: 'cpu_uso' })
  })

  it('propaga o erro do backend (tipo recusado)', async () => {
    invokeMock.mockRejectedValueOnce('tipo de histórico desconhecido: x')
    await expect(consultarHistoricoHoras('x')).rejects.toContain('desconhecido')
  })
})
