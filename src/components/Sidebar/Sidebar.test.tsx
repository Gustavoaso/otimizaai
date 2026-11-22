import { describe, it, expect, vi } from 'vitest'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Sidebar } from './Sidebar'

describe('Sidebar', () => {
  it('renderiza sem erro', () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    // Apenas verificar que não lançou exceção é suficiente; o próximo teste valida conteúdo
    expect(document.querySelector('aside')).toBeTruthy()
  })

  it('contém o texto OtimizaAí', () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    // O logo é composto por texto + span inline, então o textContent total é "OtimizaAí";
    // RTL recomenda função matcher para texto distribuído entre nós filhos
    const elemento = screen.getByText((_content, element) => element?.textContent === 'OtimizaAí')
    expect(elemento).toBeInTheDocument()
  })

  it('exibe o item Visão Geral', () => {
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)
    expect(screen.getByText('Visão Geral')).toBeInTheDocument()
  })

  it('clicar em CPU chama onNavigate com "cpu"', async () => {
    const usuario = userEvent.setup()
    const onNavigate = vi.fn()
    render(<Sidebar activeItem="visao-geral" onNavigate={onNavigate} />)

    await usuario.click(screen.getByText('CPU'))
    expect(onNavigate).toHaveBeenCalledWith('cpu')
  })
})
