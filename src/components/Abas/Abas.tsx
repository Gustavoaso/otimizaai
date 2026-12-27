import { useCallback, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import type { LucideIcon } from 'lucide-react'
import estilos from './Abas.module.css'

export interface ItemAba<Id extends string> {
  id: Id
  titulo: string
  Icone?: LucideIcon
  /** Contador em Plex Mono ao lado do título (ex.: itens na aba) */
  contador?: number | undefined
}

interface Props<Id extends string> {
  abas: ItemAba<Id>[]
  ativa: Id
  onEscolher: (id: Id) => void
  /** Nome da lista de abas para leitor de tela */
  rotulo: string
  /** Id do painel que as abas controlam (aria-controls) */
  painelId?: string
  /** Prefixo do id de cada aba (`<prefixo>-<id>`), para o painel apontar com aria-labelledby */
  prefixoId?: string
  /** Sem a linha de base de largura total, para abas dentro de uma linha de cabeçalho */
  compacta?: boolean
}

export function Abas<Id extends string>({ abas, ativa, onEscolher, rotulo, painelId, prefixoId = 'aba', compacta = false }: Props<Id>) {
  const raiz = useRef<HTMLDivElement>(null)
  const [indicador, setIndicador] = useState({ x: 0, largura: 0 })

  const medir = useCallback(() => {
    const atual = raiz.current?.querySelector<HTMLElement>('[aria-selected="true"]')
    if (!atual) return
    const x = atual.offsetLeft
    const largura = atual.offsetWidth
    setIndicador(antes => (antes.x === x && antes.largura === largura ? antes : { x, largura }))
  }, [])

  useLayoutEffect(() => {
    medir()
    window.addEventListener('resize', medir)
    return () => window.removeEventListener('resize', medir)
  }, [medir, ativa, abas])

  const aoTeclar = (e: KeyboardEvent<HTMLButtonElement>, indice: number) => {
    const ultimo = abas.length - 1
    let alvo: number | null = null
    if (e.key === 'ArrowRight') alvo = indice === ultimo ? 0 : indice + 1
    else if (e.key === 'ArrowLeft') alvo = indice === 0 ? ultimo : indice - 1
    else if (e.key === 'Home') alvo = 0
    else if (e.key === 'End') alvo = ultimo
    const proxima = alvo === null ? undefined : abas[alvo]
    if (!proxima) return
    e.preventDefault()
    onEscolher(proxima.id)
    raiz.current?.querySelectorAll<HTMLElement>('[role="tab"]')[alvo ?? 0]?.focus()
  }

  return (
    <div ref={raiz} className={`${estilos.abas} ${compacta ? estilos.compacta : ''}`} role="tablist" aria-label={rotulo}>
      <span
        className={estilos.indicador}
        aria-hidden="true"
        style={{ width: indicador.largura, transform: `translateX(${indicador.x}px)` }}
      />
      {abas.map(({ id, titulo, Icone, contador }, i) => {
        const selecionada = id === ativa
        return (
          <button
            key={id}
            type="button"
            role="tab"
            id={`${prefixoId}-${id}`}
            aria-controls={painelId}
            aria-selected={selecionada}
            tabIndex={selecionada ? 0 : -1}
            className={estilos.aba}
            onClick={() => onEscolher(id)}
            onKeyDown={e => aoTeclar(e, i)}
          >
            {Icone && <Icone size={16} strokeWidth={1.9} aria-hidden="true" />}
            {titulo}
            {contador !== undefined && ' '}
            {contador !== undefined && <span className={estilos.contador}>{contador}</span>}
          </button>
        )
      })}
    </div>
  )
}

export interface OpcaoFiltro<Id extends string> {
  id: Id
  titulo: string
  contador?: number | undefined
}

interface PropsFiltros<Id extends string> {
  opcoes: OpcaoFiltro<Id>[]
  ativo: Id
  onEscolher: (id: Id) => void
  rotulo: string
}

/** Escolha de um valor entre poucos (filtros): grupo de botões com aria-pressed, 36 px */
export function Filtros<Id extends string>({ opcoes, ativo, onEscolher, rotulo }: PropsFiltros<Id>) {
  return (
    <div className={estilos.filtros} role="group" aria-label={rotulo}>
      {opcoes.map(({ id, titulo, contador }) => (
        <button key={id} type="button" aria-pressed={id === ativo} className={estilos.filtro} onClick={() => onEscolher(id)}>
          {titulo}
          {contador !== undefined && ' '}
          {contador !== undefined && <span className={estilos.filtroNumero}>{contador}</span>}
        </button>
      ))}
    </div>
  )
}
