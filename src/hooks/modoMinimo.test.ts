import { describe, it, expect } from 'vitest'
// @ts-expect-error sem @types/node no projeto (mesmo caso de tokens/theme.test.ts)
import { readFileSync } from 'node:fs'
import { itensParaPlanejar, marcadosDoPerfil, marcadosPorPadrao, podeMarcar, TITULOS_MODO_MINIMO, tituloAlvoModoMinimo, type ItemVisivelMinimo, type ListaModoMinimo } from './modoMinimo'

const itensRs = readFileSync('src-tauri/src/otimizacoes/modo_minimo/itens.rs', 'utf8')

function item(id: ItemVisivelMinimo['item'], extra: Partial<ItemVisivelMinimo> = {}): ItemVisivelMinimo {
  return {
    item: id,
    grupo: id === 'fax' ? 'seguro' : 'depende_do_uso',
    titulo: id,
    descricao: '',
    perde: '',
    marcado_por_padrao: id === 'fax',
    estado: 'ativo',
    servicos: [],
    erro_leitura: null,
    desfazivel: false,
    reinicio_pendente: false,
    ...extra,
  }
}

function lista(itens: ItemVisivelMinimo[]): ListaModoMinimo {
  return {
    disponivel: true,
    motivo: null,
    itens,
    juntar: null,
    perfis: [{ perfil: 'jogo', titulo: 'Jogo', itens: ['fax', 'xbox', 'mapas'] }],
    ha_item_aplicado: false,
    reinicio_pendente: false,
    fase: { tipo: 'ocioso' },
  }
}

describe('modoMinimo: regras da tela (RN24d)', () => {
  it('títulos do histórico iguais aos do Rust (itens.rs), um por item e o ajuste de juntar', () => {
    for (const [id, titulo] of Object.entries(TITULOS_MODO_MINIMO)) {
      expect(itensRs, id).toContain(`"${id}"`)
      expect(itensRs, id).toContain(`titulo: "${titulo}"`)
    }
    expect(itensRs).toContain('pub const TODOS: [ItemMinimo; 14]')
    expect(Object.keys(TITULOS_MODO_MINIMO)).toHaveLength(15)
  })

  it('alvo desconhecido no histórico aparece como veio, sem quebrar', () => {
    expect(tituloAlvoModoMinimo('xbox')).toBe('Xbox')
    expect(tituloAlvoModoMinimo('outro')).toBe('outro')
    expect(tituloAlvoModoMinimo('')).toBe('')
  })

  it('só marca item ativo ou em parte, lido sem erro', () => {
    expect(podeMarcar(item('fax'))).toBe(true)
    expect(podeMarcar(item('fax', { estado: 'parcial' }))).toBe(true)
    expect(podeMarcar(item('fax', { estado: 'desligado' }))).toBe(false)
    expect(podeMarcar(item('fax', { estado: 'indisponivel' }))).toBe(false)
    expect(podeMarcar(item('fax', { erro_leitura: 'sem acesso' }))).toBe(false)
  })

  it('padrão: só o que o backend marca por padrão e pode ser marcado', () => {
    expect(marcadosPorPadrao(lista([item('fax'), item('xbox')]))).toEqual(['fax'])
    expect(marcadosPorPadrao(lista([item('fax', { estado: 'desligado' }), item('xbox')]))).toEqual([])
  })

  it('perfil troca a seleção pelos itens dele que podem ser marcados; perfil inexistente zera', () => {
    const l = lista([item('fax'), item('mapas', { estado: 'indisponivel' }), item('xbox'), item('busca')])
    expect(marcadosDoPerfil(l, 'jogo')).toEqual(['fax', 'xbox'])
    expect(marcadosDoPerfil(l, 'trabalho')).toEqual([])
  })

  it('planeja na ordem da lista e ignora o que não pode ser marcado', () => {
    const l = lista([item('fax'), item('mapas'), item('xbox', { estado: 'desligado' })])
    expect(itensParaPlanejar(l, ['mapas', 'xbox', 'fax'])).toEqual(['fax', 'mapas'])
    expect(itensParaPlanejar(l, [])).toEqual([])
  })
})
