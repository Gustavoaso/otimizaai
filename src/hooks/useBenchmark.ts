import { useCallback, useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import type { AntesDepois, JogoBenchmark, Medicao, Momento, Precisao, Progresso, StatusPresentMon } from './benchmark'

export type TelaBenchmark =
  | { tipo: 'carregando' }
  | { tipo: 'lista' }
  | { tipo: 'guia'; jogo: JogoBenchmark; momento: Momento; erro: string | null }
  | { tipo: 'medindo'; jogo: JogoBenchmark; momento: Momento; progresso: Extract<Progresso, { fase: 'medindo' }> | null; amostras: number[] }
  | { tipo: 'salvo'; jogo: JogoBenchmark; medicao: Medicao }
  | { tipo: 'interrompida'; jogo: JogoBenchmark; momento: Momento; aos_s: number; motivo: string }
  | { tipo: 'resultado'; jogo: JogoBenchmark; par: AntesDepois }

const INTERVALO_MS = 1000
/** Mais que a medição inteira (60 s): o gráfico ao vivo nunca cresce sem limite */
const MAX_AMOSTRAS = 120

interface Dados {
  lista: JogoBenchmark[]
  status: StatusPresentMon
  precisao: Precisao
  progresso: Progresso
}

async function buscarTudo(): Promise<Dados> {
  const [lista, status, precisao] = await Promise.all([
    invoke<JogoBenchmark[]>('get_jogos_benchmark'),
    invoke<StatusPresentMon>('verificar_presentmon'),
    invoke<Precisao>('get_precisao_estimativa'),
  ])
  return { lista, status, precisao, progresso: await invoke<Progresso>('get_progresso_medicao') }
}

function texto(erro: unknown, padrao: string): string {
  return typeof erro === 'string' && erro ? erro : padrao
}

/**
 * Estado da tela Benchmark de FPS: lista de jogos detectados, estado do PresentMon, medição
 * guiada (preparar, medir, resultado) e precisão da estimativa. A medição roda no Rust; aqui só
 * se pergunta o andamento a cada segundo. Ao reabrir a tela com uma medição em curso, ela segue.
 */
export function useBenchmark(ativo: boolean) {
  const [tela, setTela] = useState<TelaBenchmark>({ tipo: 'carregando' })
  const [jogos, setJogos] = useState<JogoBenchmark[]>([])
  const [presentmon, setPresentmon] = useState<StatusPresentMon | null>(null)
  const [precisao, setPrecisao] = useState<Precisao | null>(null)
  const [iniciando, setIniciando] = useState(false)
  const [erroLista, setErroLista] = useState<string | null>(null)
  const jogosRef = useRef<JogoBenchmark[]>([])

  const aplicar = useCallback((d: Dados) => {
    jogosRef.current = d.lista
    setJogos(d.lista)
    setPresentmon(d.status)
    setPrecisao(d.precisao)
    setErroLista(null)
    // Medição já em curso (a tela foi fechada e reaberta): volta para ela
    const p = d.progresso
    const jogo = p.fase === 'medindo' ? d.lista.find(j => j.id === p.jogo_id) : undefined
    setTela(p.fase === 'medindo' && jogo ? { tipo: 'medindo', jogo, momento: p.momento, progresso: p, amostras: p.fps_agora == null ? [] : [p.fps_agora] } : { tipo: 'lista' })
  }, [])

  const falhar = useCallback((erro: unknown) => {
    setErroLista(texto(erro, 'Não foi possível ler os jogos deste PC.'))
    setTela({ tipo: 'lista' })
  }, [])

  const carregar = useCallback(() => buscarTudo().then(aplicar, falhar), [aplicar, falhar])

  useEffect(() => {
    if (!ativo) return
    let vivo = true
    void buscarTudo().then(
      d => vivo && aplicar(d),
      e => vivo && falhar(e),
    )
    return () => {
      vivo = false
    }
  }, [ativo, aplicar, falhar])

  const telaRef = useRef(tela)
  useEffect(() => {
    telaRef.current = tela
  }, [tela])

  const atualizarListas = useCallback(async () => {
    try {
      const [lista, prec] = await Promise.all([invoke<JogoBenchmark[]>('get_jogos_benchmark'), invoke<Precisao>('get_precisao_estimativa')])
      jogosRef.current = lista
      setJogos(lista)
      setPrecisao(prec)
    } catch {
      // A lista antiga segue na tela
    }
  }, [])

  const emMedicao = tela.tipo === 'medindo'
  useEffect(() => {
    if (!emMedicao) return
    let vivo = true
    const id = setInterval(async () => {
      try {
        const p = await invoke<Progresso>('get_progresso_medicao')
        const atual = telaRef.current
        if (!vivo || atual.tipo !== 'medindo') return
        if (p.fase === 'medindo') {
          setTela({ ...atual, progresso: p, amostras: p.fps_agora == null ? atual.amostras : [...atual.amostras, p.fps_agora].slice(-MAX_AMOSTRAS) })
        } else if (p.fase === 'concluida') {
          await atualizarListas()
          if (!vivo) return
          if (p.medicao.momento === 'antes') {
            setTela({ tipo: 'salvo', jogo: atual.jogo, medicao: p.medicao })
          } else {
            const par = await invoke<AntesDepois | null>('get_resultado_benchmark', { jogoId: p.medicao.jogo_id })
            if (vivo) setTela(par ? { tipo: 'resultado', jogo: atual.jogo, par } : { tipo: 'lista' })
          }
        } else if (p.fase === 'interrompida') {
          setTela({ tipo: 'interrompida', jogo: atual.jogo, momento: atual.momento, aos_s: p.aos_s, motivo: p.motivo })
        } else {
          setTela({ tipo: 'lista' })
        }
      } catch {
        // Falha pontual de leitura: tenta de novo no próximo segundo
      }
    }, INTERVALO_MS)
    return () => {
      vivo = false
      clearInterval(id)
    }
  }, [emMedicao, atualizarListas])

  const recarregar = useCallback(() => {
    setErroLista(null)
    return carregar()
  }, [carregar])

  const abrirGuia = useCallback((jogo: JogoBenchmark, momento: Momento) => setTela({ tipo: 'guia', jogo, momento, erro: null }), [])

  const verResultado = useCallback(async (jogo: JogoBenchmark) => {
    try {
      const par = await invoke<AntesDepois | null>('get_resultado_benchmark', { jogoId: jogo.id })
      setTela(par && par.depois ? { tipo: 'resultado', jogo, par } : { tipo: 'guia', jogo, momento: par ? 'depois' : 'antes', erro: null })
    } catch (erro) {
      setTela({ tipo: 'guia', jogo, momento: 'antes', erro: texto(erro, 'Não foi possível ler as medições.') })
    }
  }, [])

  // Clicar em "Iniciar medição" é o consentimento explícito (RN08): o texto ao lado diz o que é lido
  const iniciar = useCallback(async (jogo: JogoBenchmark, momento: Momento) => {
    // Clique duplo não pode mandar dois pedidos: o botão fica desligado até o command responder
    setIniciando(true)
    try {
      await invoke('iniciar_medicao', { jogoId: jogo.id, momento, consentimento: true })
      setTela({ tipo: 'medindo', jogo, momento, progresso: null, amostras: [] })
    } catch (erro) {
      setTela({ tipo: 'guia', jogo, momento, erro: texto(erro, 'Não foi possível iniciar a medição.') })
    } finally {
      setIniciando(false)
    }
  }, [])

  const cancelar = useCallback(async () => {
    try {
      await invoke('cancelar_medicao')
    } finally {
      setTela({ tipo: 'lista' })
    }
  }, [])

  const voltar = useCallback(() => setTela({ tipo: 'lista' }), [])

  return { tela, iniciando, jogos, presentmon, precisao, erroLista, recarregar, abrirGuia, verResultado, iniciar, cancelar, voltar }
}
