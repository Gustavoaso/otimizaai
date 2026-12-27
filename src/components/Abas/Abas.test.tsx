import { describe, it, expect, vi, afterEach } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
// @ts-expect-error sem @types/node no projeto (mesmo caso de tokens/theme.test.ts)
import { readFileSync } from 'node:fs'
import { Power } from 'lucide-react'
import { Abas, Filtros } from './Abas'

type Id = 'a' | 'b' | 'c'
const ABAS = [
  { id: 'a' as const, titulo: 'Ajustes', Icone: Power, contador: 3 },
  { id: 'b' as const, titulo: 'Inicialização', contador: 14 },
  { id: 'c' as const, titulo: 'Avançado' },
]

function montar(ativa: Id = 'a') {
  const onEscolher = vi.fn()
  render(<Abas abas={ABAS} ativa={ativa} onEscolher={onEscolher} rotulo="Seções" painelId="painel" />)
  return onEscolher
}

afterEach(cleanup)

describe('Abas: semântica', () => {
  it('é uma tablist nomeada, com uma aba por item e só a ativa selecionada', () => {
    montar('b')
    expect(screen.getByRole('tablist', { name: 'Seções' })).toBeInTheDocument()
    const abas = screen.getAllByRole('tab')
    expect(abas).toHaveLength(3)
    expect(abas.map(a => a.getAttribute('aria-selected'))).toEqual(['false', 'true', 'false'])
  })

  it('só a aba ativa entra na ordem do Tab (roving tabindex) e todas apontam para o painel', () => {
    montar('b')
    expect(screen.getAllByRole('tab').map(a => a.tabIndex)).toEqual([-1, 0, -1])
    for (const aba of screen.getAllByRole('tab')) expect(aba).toHaveAttribute('aria-controls', 'painel')
  })

  it('o contador entra no nome da aba, em texto, e some quando não existe', () => {
    montar()
    expect(screen.getByRole('tab', { name: 'Ajustes 3' })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: 'Inicialização 14' })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: 'Avançado' })).toBeInTheDocument()
  })

  it('o ícone é decorativo (aria-hidden)', () => {
    montar()
    expect(screen.getByRole('tab', { name: 'Ajustes 3' }).querySelector('svg')).toHaveAttribute('aria-hidden', 'true')
  })

  it('cada aba tem id previsível para o painel apontar com aria-labelledby', () => {
    montar()
    expect(screen.getByRole('tab', { name: 'Avançado' })).toHaveAttribute('id', 'aba-c')
  })
})

describe('Abas: clique e teclado', () => {
  it('clicar escolhe a aba', () => {
    const onEscolher = montar()
    fireEvent.click(screen.getByRole('tab', { name: 'Avançado' }))
    expect(onEscolher).toHaveBeenCalledWith('c')
  })

  it('seta para a direita vai à próxima e volta à primeira no fim; foco acompanha', () => {
    const onEscolher = montar('a')
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Ajustes 3' }), { key: 'ArrowRight' })
    expect(onEscolher).toHaveBeenLastCalledWith('b')
    expect(screen.getByRole('tab', { name: 'Inicialização 14' })).toHaveFocus()
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Avançado' }), { key: 'ArrowRight' })
    expect(onEscolher).toHaveBeenLastCalledWith('a')
  })

  it('seta para a esquerda volta e, na primeira, vai à última', () => {
    const onEscolher = montar('a')
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Ajustes 3' }), { key: 'ArrowLeft' })
    expect(onEscolher).toHaveBeenLastCalledWith('c')
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Avançado' }), { key: 'ArrowLeft' })
    expect(onEscolher).toHaveBeenLastCalledWith('b')
  })

  it('Home vai à primeira e End à última', () => {
    const onEscolher = montar('b')
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Inicialização 14' }), { key: 'End' })
    expect(onEscolher).toHaveBeenLastCalledWith('c')
    expect(screen.getByRole('tab', { name: 'Avançado' })).toHaveFocus()
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Inicialização 14' }), { key: 'Home' })
    expect(onEscolher).toHaveBeenLastCalledWith('a')
  })

  it('outras teclas não fazem nada', () => {
    const onEscolher = montar()
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Ajustes 3' }), { key: 'ArrowDown' })
    fireEvent.keyDown(screen.getByRole('tab', { name: 'Ajustes 3' }), { key: 'a' })
    expect(onEscolher).not.toHaveBeenCalled()
  })
})

describe('Filtros', () => {
  const opcoes = [
    { id: 'todos' as const, titulo: 'Todos', contador: 4 },
    { id: 'ligados' as const, titulo: 'Ligados', contador: 3 },
  ]

  it('é um grupo de botões com aria-pressed e o número no nome', () => {
    const onEscolher = vi.fn()
    render(<Filtros opcoes={opcoes} ativo="ligados" onEscolher={onEscolher} rotulo="Filtro de apps" />)
    expect(screen.getByRole('group', { name: 'Filtro de apps' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Todos 4' })).toHaveAttribute('aria-pressed', 'false')
    expect(screen.getByRole('button', { name: 'Ligados 3' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(screen.getByRole('button', { name: 'Todos 4' }))
    expect(onEscolher).toHaveBeenCalledWith('todos')
  })
})

// O jsdom não aplica CSS de módulo: lê o arquivo para provar as medidas do mockup (variação B)
const css: string = readFileSync('src/components/Abas/Abas.module.css', 'utf8')

describe('Abas: CSS do mockup', () => {
  it('aba de 44 px (alvo mínimo), barra do indicador de 3 px e acento só por token', () => {
    expect(css).toMatch(/\.aba \{[^}]*height: 44px/)
    expect(css).toMatch(/\.indicador \{[^}]*height: 3px[^}]*background: var\(--c-sel\)/)
    expect(css).toMatch(/\.aba\[aria-selected='true'\] \{[^}]*background: var\(--c-selbg\)/)
    expect(css).toMatch(/\.aba:focus-visible \{[^}]*outline: 2px solid var\(--c-sel\)/)
  })
  it('ativa se diferencia por cor, peso do texto e sublinhado (não só por cor)', () => {
    expect(css).toMatch(/\.aba\[aria-selected='true'\] \{[^}]*font-weight: 600/)
  })
  it('sem movimento, o indicador e as abas não animam', () => {
    expect(css).toMatch(/prefers-reduced-motion: reduce\)[^]*\.indicador[^]*transition: none/)
  })
})
