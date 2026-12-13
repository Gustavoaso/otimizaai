import { describe, it, expect } from 'vitest'
import { render, screen } from '@testing-library/react'
import { useExplorar } from './explorar'

function Sonda() {
  const { fase, atalhos, recentes, erroAcao } = useExplorar()
  return (
    <p>
      {fase.tipo} {atalhos.length} {recentes.length} {erroAcao}
    </p>
  )
}

describe('useExplorar sem o provedor', () => {
  it('fica no início, vazio, e avisa que só funciona dentro do aplicativo', () => {
    render(<Sonda />)
    expect(screen.getByText('inicio 0 0 O Explorar disco só funciona dentro do aplicativo.')).toBeInTheDocument()
  })
})
