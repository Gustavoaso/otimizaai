import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { vi, describe, it, expect, afterEach } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ProvedorLimiares } from '../../hooks/ProvedorLimiares'
import { CRITICO_PADRAO, type Criticos } from '../../components/Detalhe/regras-detalhe'
import { Configuracoes } from './Configuracoes'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const invokeMock = vi.mocked(invoke)

// Rust simulado: guarda o que recebe, como os commands reais (limiares.rs recusa o que a UI já recusou)
function rustSimulado(guardado: Criticos = CRITICO_PADRAO, recusa?: string) {
  const estado = { guardado }
  invokeMock.mockImplementation(async (comando: string, args?: unknown) => {
    if (comando === 'get_limiares') return estado.guardado
    if (comando === 'salvar_limiares') {
      if (recusa) throw recusa
      estado.guardado = (args as { limiares: Criticos }).limiares
      return estado.guardado
    }
    if (comando === 'restaurar_limiares') {
      estado.guardado = CRITICO_PADRAO
      return estado.guardado
    }
    throw new Error(`comando inesperado: ${comando}`)
  })
  return estado
}

async function abrir(guardado?: Criticos, recusa?: string) {
  const estado = rustSimulado(guardado, recusa)
  render(
    <ProvedorLimiares>
      <Configuracoes />
    </ProvedorLimiares>,
  )
  await waitFor(() => expect(invokeMock.mock.calls.some(([comando]) => comando === 'get_limiares')).toBe(true))
  return estado
}

const campo = (rotulo: string) => screen.getByLabelText(`Limite crítico de ${rotulo}`) as HTMLInputElement
const digitar = (rotulo: string, valor: string) => fireEvent.change(campo(rotulo), { target: { value: valor } })
const salvar = () => fireEvent.click(screen.getByRole('button', { name: 'Salvar limites' }))
const chamadasDeSalvar = () => invokeMock.mock.calls.filter(([c]) => c === 'salvar_limiares')

describe('Configurações: limites Críticos (RN18)', () => {
  afterEach(() => {
    cleanup()
    vi.clearAllMocks()
  })

  it('mostra os padrões e o Warn fixo, em texto', async () => {
    await abrir()
    expect(campo('CPU — uso').value).toBe('90')
    expect(campo('CPU — temperatura').value).toBe('85')
    expect(campo('GPU — temperatura').value).toBe('85')
    expect(campo('RAM — uso').value).toBe('90')
    expect(campo('Disco — uso').value).toBe('95')
    expect(screen.getAllByText('75 %')).toHaveLength(2)
    expect(screen.getAllByText('70 °C')).toHaveLength(2)
  })

  it('mostra o valor que estava guardado ao abrir', async () => {
    await abrir({ ...CRITICO_PADRAO, ramUso: 80 })
    await waitFor(() => expect(campo('RAM — uso').value).toBe('80'))
  })

  it('salva os valores editados e avisa', async () => {
    const rust = await abrir()
    digitar('CPU — uso', '80')
    digitar('GPU — temperatura', '95')
    salvar()

    expect(await screen.findByRole('status')).toHaveTextContent('Limites salvos')
    expect(rust.guardado).toEqual({ ...CRITICO_PADRAO, cpuUso: 80, gpuTemperatura: 95 })
    expect(invokeMock).toHaveBeenCalledWith('salvar_limiares', { limiares: rust.guardado })
  })

  it.each([
    ['CPU — uso', '101', 'deve ficar entre 50% e 100%'],
    ['CPU — uso', '49', 'deve ficar entre 50% e 100%'],
    ['CPU — temperatura', '59', 'deve ficar entre 60°C e 100°C'],
    ['RAM — uso', '75', 'precisa ser maior que o de atenção (75%)'],
    ['Disco — uso', '80', 'precisa ser maior que o de atenção (80%)'],
    ['GPU — temperatura', '70', 'precisa ser maior que o de atenção (70°C)'],
    ['RAM — uso', '', 'informe um número inteiro'],
    ['RAM — uso', '90.5', 'informe um número inteiro'],
  ])('recusa %s = "%s" com o motivo e não grava', async (rotulo, valor, motivo) => {
    await abrir()
    digitar(rotulo, valor)
    salvar()

    expect(await screen.findByRole('alert')).toHaveTextContent(motivo)
    expect(chamadasDeSalvar()).toHaveLength(0)
  })

  it('aceita os extremos da faixa', async () => {
    const rust = await abrir()
    digitar('CPU — uso', '100')
    digitar('CPU — temperatura', '71')
    salvar()

    await screen.findByRole('status')
    expect(rust.guardado.cpuUso).toBe(100)
    expect(rust.guardado.cpuTemperatura).toBe(71)
  })

  it('mostra a recusa que o Rust devolver', async () => {
    await abrir(undefined, 'Não foi possível guardar os limites (disco cheio). Libere espaço e tente de novo.')
    digitar('CPU — uso', '80')
    salvar()

    expect(await screen.findByRole('alert')).toHaveTextContent('disco cheio')
    expect(screen.queryByRole('status')).toBeNull()
  })

  it('Restaurar padrão volta os campos ao padrão sem pedir confirmação', async () => {
    const rust = await abrir({ ...CRITICO_PADRAO, cpuUso: 80, discoUso: 85 })
    await waitFor(() => expect(campo('CPU — uso').value).toBe('80'))

    fireEvent.click(screen.getByRole('button', { name: 'Restaurar padrão' }))

    expect(await screen.findByRole('status')).toHaveTextContent('restaurados para o padrão')
    expect(rust.guardado).toEqual(CRITICO_PADRAO)
    await waitFor(() => expect(campo('CPU — uso').value).toBe('90'))
    expect(campo('Disco — uso').value).toBe('95')
  })
})
