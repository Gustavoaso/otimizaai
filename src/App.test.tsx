import { describe, it, expect, vi } from 'vitest'
import { render, screen } from '@testing-library/react'
import App from './App'

// Mock Tauri API — não há IPC em testes unitários
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockResolvedValue(''),
}))

describe('App', () => {
  it('renderiza sem erros', () => {
    render(<App />)
    // Verifica que o app renderizou mostrando o logotipo (texto distribuído entre nós)
    const logo = screen.getByText((_content, element) => element?.textContent === 'OtimizaAí')
    expect(logo).toBeInTheDocument()
  })
})
