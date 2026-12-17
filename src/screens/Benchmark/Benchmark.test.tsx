import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { act, cleanup, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { invoke, type InvokeArgs } from '@tauri-apps/api/core'
import { Benchmark } from './Benchmark'
import { textoVariacao, variacaoPct, veredictoDaMedicao, type JogoBenchmark, type Medicao, type Precisao, type Progresso } from '../../hooks/benchmark'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const invokeMock = vi.mocked(invoke)

const ORBITAL: JogoBenchmark = { id: 'orbital', nome: 'Orbital Frontier', steam_app_id: 1, genero: 'Ação', ano: 2024, loja: 'Steam', em_execucao: true, bloqueio_anticheat: null, ultima: null }
const ARENA: JogoBenchmark = { ...ORBITAL, id: 'arena', nome: 'Arena Zero', steam_app_id: 2, em_execucao: false, bloqueio_anticheat: 'Usa o anticheat Easy Anti-Cheat, que pode tratar a captura de quadros como violação. O teste fica desligado até o jogo ser testado e liberado.' }
const SEM_PRECISAO: Precisao = { jogos_medidos: 0, dentro_da_faixa: 0, erro_medio_pct: null, linhas: [] }

function medicao(momento: 'antes' | 'depois', media: number, low: number, ft: number): Medicao {
  return { jogo_id: 'orbital', momento, criado_em: 1_765_700_000, duracao_s: 60, quadros: 3000, media_fps: media, low1_fps: low, frame_time_ms: ft, serie_ms: [ft, ft + 1, ft - 1], faixa_min: null, faixa_max: null }
}

interface Cenario {
  plataforma?: string
  jogos?: JogoBenchmark[]
  presentmon?: string
  precisao?: Precisao
  progresso?: Progresso[]
  par?: unknown
  iniciar?: string
  /** Já há uma medição andando ao abrir a tela */
  emCurso?: boolean
}

function simular(c: Cenario = {}) {
  const fila = [...(c.progresso ?? [])]
  // Antes de iniciar, não há medição em curso (a tela só retoma uma que já existe)
  let iniciada = c.emCurso ?? false
  invokeMock.mockImplementation(async (cmd: string) => {
    switch (cmd) {
      case 'get_plataforma': return c.plataforma ?? 'windows'
      case 'get_jogos_benchmark': return c.jogos ?? [ORBITAL, ARENA]
      case 'verificar_presentmon': return { situacao: c.presentmon ?? 'ok', versao: '2.6.1' }
      case 'get_precisao_estimativa': return c.precisao ?? SEM_PRECISAO
      case 'get_progresso_medicao': if (!iniciada) return { fase: 'ocioso' }
        return fila.length > 1 ? fila.shift() : (fila[0] ?? { fase: 'ocioso' })
      case 'get_resultado_benchmark': return c.par ?? null
      case 'iniciar_medicao': if (c.iniciar) throw c.iniciar; iniciada = true; return undefined
      default: return undefined
    }
  })
}

const noWindows = async (c?: Cenario) => {
  simular(c)
  render(<Benchmark onNavegar={navegar} />)
}
const navegar = vi.fn()

describe('Benchmark de FPS: lista e estados', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(() => { cleanup(); vi.useRealTimers() })

  it('estado 1 e 6: lista jogos, anticheat com motivo escrito e convite sem medição', async () => {
    await noWindows()
    expect(await screen.findByText('2 detectados')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Medir Orbital Frontier' })).toBeEnabled()
    expect(screen.getByRole('button', { name: 'Teste desligado para Arena Zero' })).toBeDisabled()
    expect(screen.getByText(/Usa o anticheat Easy Anti-Cheat/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Ainda sem medição de FPS' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Começar medição guiada' })).toBeEnabled()
    await userEvent.click(screen.getByRole('button', { name: 'Vai rodar?' }))
    expect(navegar).toHaveBeenCalledWith('vai-rodar')
  })

  it('estado 7: fora do Windows diz o motivo e não chama nenhum command de medição', async () => {
    await noWindows({ plataforma: 'macos' })
    expect(await screen.findByRole('heading', { name: 'Benchmark de FPS só existe no Windows' })).toBeInTheDocument()
    expect(screen.getByText(/No macOS/)).toBeInTheDocument()
    expect(invokeMock.mock.calls.map(([c]) => c)).toEqual(['get_plataforma'])
    await userEvent.click(screen.getByRole('button', { name: 'Abrir Vai rodar?' }))
    expect(navegar).toHaveBeenCalledWith('vai-rodar')
  })

  it('estado 8a: PresentMon ausente bloqueia o Medir e "Como resolver" expande o texto', async () => {
    await noWindows({ presentmon: 'ausente' })
    const alerta = await screen.findByRole('alert')
    expect(alerta).toHaveTextContent('PresentMon não encontrado')
    expect(screen.getByRole('button', { name: 'Medir Orbital Frontier' })).toBeDisabled()
    expect(screen.queryByText(/Reinstale o OtimizaAí/)).not.toBeInTheDocument()
    await userEvent.click(within(alerta).getByRole('button', { name: 'Como resolver' }))
    expect(screen.getByText(/Reinstale o OtimizaAí/)).toBeInTheDocument()
  })

  it('checksum diferente também é erro e não deixa medir', async () => {
    await noWindows({ presentmon: 'divergente' })
    expect(await screen.findByRole('alert')).toHaveTextContent('checksum diferente')
    expect(screen.getByRole('button', { name: 'Começar medição guiada' })).toBeDisabled()
  })

  it('estado 9: mostra a precisão real; sem jogo curado medido, só a nota', async () => {
    const precisao: Precisao = {
      jogos_medidos: 2, dentro_da_faixa: 1, erro_medio_pct: 5.4,
      linhas: [
        { jogo_id: 'a', jogo_nome: 'Orbital Frontier', faixa_min: 40, faixa_max: 55, medido_fps: 52, situacao: 'dentro', erro_pct: 5.77 },
        { jogo_id: 'b', jogo_nome: 'Vale das Sombras', faixa_min: 70, faixa_max: 90, medido_fps: 94, situacao: 'acima', erro_pct: 4.3 },
      ],
    }
    await noWindows({ precisao, jogos: [{ ...ORBITAL, ultima: { criado_em: 1_765_700_000, media_fps: 52 } }] })
    const sec = await screen.findByRole('region', { name: 'Precisão da estimativa do Vai rodar?' })
    expect(within(sec).getByText('1 de 2')).toBeInTheDocument()
    expect(within(sec).getByText('Dentro da faixa', { selector: 'span' })).toBeInTheDocument()
    expect(within(sec).getByText('Acima da faixa')).toBeInTheDocument()
    expect(within(sec).getByText('5%')).toBeInTheDocument()
    expect(within(sec).getByText(/Estimativa, não medição/)).toBeInTheDocument()
    expect(screen.getByText(/Última medição: \d\d\/\d\d · média 52 FPS/)).toBeInTheDocument()
    expect(screen.queryByRole('heading', { name: 'Ainda sem medição de FPS' })).not.toBeInTheDocument()
  })

  it('sem jogo detectado explica e desativa o convite', async () => {
    await noWindows({ jogos: [] })
    expect(await screen.findByText(/Nenhum jogo do catálogo foi detectado/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Começar medição guiada' })).toBeDisabled()
    expect(screen.getByText(/Precisão da estimativa: ainda sem jogo/)).toBeInTheDocument()
  })

  it('falha ao ler a lista vira alerta com Tentar de novo', async () => {
    invokeMock.mockImplementation(async (cmd: string) => {
      if (cmd === 'get_plataforma') return 'windows'
      throw 'Falhou a leitura.'
    })
    render(<Benchmark />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Falhou a leitura.')
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeInTheDocument()
  })
})

describe('Benchmark de FPS: medição guiada', () => {
  beforeEach(() => vi.clearAllMocks())
  afterEach(() => { cleanup(); vi.useRealTimers() })

  async function abrirGuia(c?: Cenario) {
    await noWindows(c)
    await userEvent.click(await screen.findByRole('button', { name: 'Medir Orbital Frontier' }))
  }

  it('estado 2: passos e consentimento; iniciar manda só id, momento e consentimento', async () => {
    await abrirGuia()
    expect(screen.getByText('Medição Antes · otimizações ainda não aplicadas')).toBeInTheDocument()
    expect(screen.getByText('Abra o jogo e entre no benchmark interno')).toBeInTheDocument()
    expect(screen.getByText(/você autoriza o app a ler só os tempos de cada quadro/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    expect(invokeMock).toHaveBeenCalledWith('iniciar_medicao', { jogoId: 'orbital', momento: 'antes', consentimento: true })
    expect(await screen.findByRole('progressbar', { name: 'Progresso da medição' })).toBeInTheDocument()
  })

  it('enquanto o pedido de início está pendente o botão fica desligado e o clique duplo manda um só', async () => {
    simular()
    const base = invokeMock.getMockImplementation()!
    let liberar: () => void = () => {}
    invokeMock.mockImplementation(async (cmd: string, a?: InvokeArgs) => {
      if (cmd === 'iniciar_medicao') await new Promise<void>(r => { liberar = r })
      return base(cmd, a)
    })
    render(<Benchmark onNavegar={navegar} />)
    await userEvent.click(await screen.findByRole('button', { name: 'Medir Orbital Frontier' }))
    const botao = screen.getByRole('button', { name: 'Iniciar medição' })
    await userEvent.click(botao)
    expect(botao).toBeDisabled()
    await userEvent.click(botao)
    expect(invokeMock.mock.calls.filter(([c]) => c === 'iniciar_medicao')).toHaveLength(1)
    await act(async () => liberar())
  })

  it('recusa do backend (jogo fechado) aparece no guia sem sair dele', async () => {
    await abrirGuia({ iniciar: 'Não achei o jogo aberto. Abra o jogo e volte.' })
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    expect(await screen.findByText('Não achei o jogo aberto. Abra o jogo e volte.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Iniciar medição' })).toBeInTheDocument()
  })

  it('estado 3, 4: mede com número e texto e termina com o Antes salvo', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const andando: Progresso = { fase: 'medindo', jogo_id: 'orbital', momento: 'antes', decorrido_s: 38, duracao_s: 60, quadros: 2280, fps_agora: 48 }
    await abrirGuia({ progresso: [andando, { fase: 'concluida', medicao: medicao('antes', 47, 31, 21.3) }] })
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    await act(async () => { await vi.advanceTimersByTimeAsync(1000) })
    expect(screen.getByText('38 / 60 s')).toBeInTheDocument()
    expect(screen.getByText('48')).toBeInTheDocument()
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '38')
    await act(async () => { await vi.advanceTimersByTimeAsync(1000) })
    expect(await screen.findByText('Medição Antes salva: média 47 FPS, 1% low 31 FPS.')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Ir para Otimizações' }))
    expect(navegar).toHaveBeenCalledWith('otimizacoes')
    await userEvent.click(screen.getByRole('button', { name: 'Medir o Depois' }))
    expect(screen.getByText('Medição Depois · com as otimizações aplicadas')).toBeInTheDocument()
  })

  it('RN25: o gráfico ao vivo junta o FPS agora de cada segundo, com último, mínimo e máximo em texto', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const p = (decorrido_s: number, fps_agora: number | null): Progresso => ({ fase: 'medindo', jogo_id: 'orbital', momento: 'antes', decorrido_s, duracao_s: 60, quadros: decorrido_s * 50, fps_agora })
    await abrirGuia({ progresso: [p(1, null), p(2, 60), p(3, 42), p(4, 51)] })
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    expect(screen.getByText(/aguardando os primeiros quadros/)).toBeInTheDocument()
    await act(async () => { await vi.advanceTimersByTimeAsync(1000) })
    expect(screen.getByText(/aguardando os primeiros quadros/)).toBeInTheDocument()
    for (let i = 0; i < 3; i++) await act(async () => { await vi.advanceTimersByTimeAsync(1000) })
    expect(screen.getByRole('img', { name: /Gráfico de FPS ao vivo/ })).toBeInTheDocument()
    expect(screen.getByText('FPS ao vivo · Agora 51 FPS, mínimo 42 FPS, máximo 60 FPS, 3 amostras.')).toBeInTheDocument()
  })

  it('parar e descartar chama o cancelamento e volta à lista', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    await abrirGuia({ progresso: [{ fase: 'medindo', jogo_id: 'orbital', momento: 'antes', decorrido_s: 5, duracao_s: 60, quadros: 100, fps_agora: null }] })
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    await userEvent.click(screen.getByRole('button', { name: 'Parar e descartar' }))
    expect(invokeMock).toHaveBeenCalledWith('cancelar_medicao')
    expect(await screen.findByText('2 detectados')).toBeInTheDocument()
  })

  it('estado 8b: medição interrompida diz até quando e que nada foi salvo', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    await abrirGuia({ progresso: [{ fase: 'interrompida', jogo_id: 'orbital', aos_s: 24, motivo: 'O jogo foi fechado durante a medição. Nada foi salvo e nada foi alterado no seu PC.' }] })
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    await act(async () => { await vi.advanceTimersByTimeAsync(1000) })
    const alerta = await screen.findByRole('alert')
    expect(alerta).toHaveTextContent('Medição interrompida aos 24 s')
    expect(alerta).toHaveTextContent('Nada foi salvo')
    await userEvent.click(within(alerta).getByRole('button', { name: 'Medir de novo' }))
    expect(screen.getByText('Medição Antes · otimizações ainda não aplicadas')).toBeInTheDocument()
  })

  it('estado 5: depois concluído mostra antes × depois com texto e sinal', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    const antes = medicao('antes', 47, 31, 21.3)
    const depois = medicao('depois', 56, 41, 17.9)
    simular({ progresso: [{ fase: 'concluida', medicao: depois }], par: { antes, depois } })
    render(<Benchmark onNavegar={navegar} />)
    await userEvent.click(await screen.findByRole('button', { name: 'Medir Orbital Frontier' }))
    // Vai direto para o "depois" pelo Resultado do jogo sem par completo
    invokeMock.mockClear()
    simular({ progresso: [{ fase: 'concluida', medicao: depois }], par: { antes, depois } })
    await userEvent.click(screen.getByRole('button', { name: 'Iniciar medição' }))
    await act(async () => { await vi.advanceTimersByTimeAsync(1000) })
    const sec = await screen.findByRole('region', { name: 'Resultado antes e depois' })
    expect(within(sec).getByText('Melhorou')).toBeInTheDocument()
    expect(within(sec).getByText(/\+19%/)).toBeInTheDocument()
    expect(within(sec).getByText(/\+32%/)).toBeInTheDocument()
    expect(within(sec).getByText(/-16%/)).toBeInTheDocument()
    expect(within(sec).getByText(/-16%/)).toHaveTextContent('melhor')
    expect(within(sec).getByRole('img', { name: /Frame time ao longo da medição/ })).toBeInTheDocument()
    await userEvent.click(within(sec).getByRole('button', { name: 'Ver otimizações aplicadas' }))
    expect(navegar).toHaveBeenCalledWith('otimizacoes')
  })

  it('reabrir a tela com medição em curso volta para ela', async () => {
    await noWindows({ emCurso: true, progresso: [{ fase: 'medindo', jogo_id: 'orbital', momento: 'depois', decorrido_s: 10, duracao_s: 60, quadros: 600, fps_agora: 55 }] })
    expect(await screen.findByText('10 / 60 s')).toBeInTheDocument()
    expect(screen.getByText(/Medindo "Depois" em Orbital Frontier/)).toBeInTheDocument()
  })
})

describe('Benchmark de FPS: regras puras', () => {
  it('variação em porcento e texto com sinal', () => {
    expect(textoVariacao(variacaoPct(47, 56))).toBe('+19%')
    expect(textoVariacao(variacaoPct(21.3, 17.9))).toBe('-16%')
    expect(textoVariacao(variacaoPct(50, 50))).toBe('0%')
    for (const ruim of [variacaoPct(0, 5), variacaoPct(-1, 5), variacaoPct(NaN, 5), variacaoPct(5, Infinity)]) expect(ruim).toBeNull()
    expect(textoVariacao(null)).toBe('—')
  })

  it('veredito ignora ruído de até 2%', () => {
    const par = (d: number) => ({ antes: medicao('antes', 100, 1, 1), depois: medicao('depois', d, 1, 1) })
    expect(veredictoDaMedicao(par(110))).toBe('melhorou')
    expect(veredictoDaMedicao(par(101))).toBe('sem_mudanca')
    expect(veredictoDaMedicao(par(99))).toBe('sem_mudanca')
    expect(veredictoDaMedicao(par(90))).toBe('piorou')
    expect(veredictoDaMedicao({ antes: medicao('antes', 0, 1, 1), depois: medicao('depois', 5, 1, 1) })).toBeNull()
  })
})
