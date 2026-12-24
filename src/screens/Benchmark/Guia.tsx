import { CircleCheck, Loader } from 'lucide-react'
import { fps, type JogoBenchmark, type Medicao, type Momento } from '../../hooks/benchmark'
import type { TelaBenchmark } from '../../hooks/useBenchmark'
import { GraficoFps } from './GraficoFps'
import base from '../VaiRodar/VaiRodar.module.css'
import styles from './Benchmark.module.css'

type Passo = 'preparar' | 'medir' | 'resultado'
const PASSOS: { id: Passo; rotulo: string }[] = [
  { id: 'preparar', rotulo: 'Preparar' },
  { id: 'medir', rotulo: 'Medir' },
  { id: 'resultado', rotulo: 'Resultado' },
]

/** Passos com número ou "✓": o atual e os feitos se distinguem por texto, não só pela borda */
export function Passos({ atual }: { atual: Passo | 'fim' }) {
  const posicao = atual === 'fim' ? 3 : PASSOS.findIndex(p => p.id === atual)
  return (
    <ol className={styles.passos} aria-label="Passos da medição">
      {PASSOS.map((p, i) => {
        const feito = i < posicao
        return (
          <li key={p.id} className={`${styles.passo} ${i === posicao ? styles.passoAtual : ''} ${feito ? styles.passoFeito : ''}`} aria-current={i === posicao ? 'step' : undefined}>
            <span className={styles.numero} aria-hidden="true">
              {feito ? '✓' : i + 1}
            </span>
            {p.rotulo}
            {feito && <span className={base.somenteLeitor}> (feito)</span>}
          </li>
        )
      })}
    </ol>
  )
}

const TITULO_MOMENTO: Record<Momento, string> = {
  antes: 'Medição Antes · otimizações ainda não aplicadas',
  depois: 'Medição Depois · com as otimizações aplicadas',
}

/** Estado 2: instruções e o botão que dá o consentimento */
export function Preparar({ jogo, momento, erro, iniciando, onIniciar, onCancelar }: { jogo: JogoBenchmark; momento: Momento; erro: string | null; iniciando: boolean; onIniciar: () => void; onCancelar: () => void }) {
  return (
    <section className={base.card} aria-label="Medição guiada">
      <Passos atual="preparar" />
      <div className={styles.cabecalhoLista}>
        <div>
          <div className={base.gn}>{jogo.nome}</div>
          <div className={base.muted}>{TITULO_MOMENTO[momento]}</div>
        </div>
        <span className={base.chip + ' ' + base.chipNeutro}>60 s</span>
      </div>
      <ol className={styles.instrucoes}>
        <li>
          <span className={styles.numero} aria-hidden="true">1</span>
          <div>
            <strong>Abra o jogo e entre no benchmark interno</strong>
            <span className={base.muted}>Em Opções &gt; Vídeo &gt; Executar benchmark. Sem benchmark interno, jogue um trecho repetível.</span>
          </div>
        </li>
        <li>
          <span className={styles.numero} aria-hidden="true">2</span>
          <div>
            <strong>Volte aqui e toque em Iniciar medição</strong>
            <span className={base.muted}>O app começa a medir e avisa quando terminar.</span>
          </div>
        </li>
        <li>
          <span className={styles.numero} aria-hidden="true">3</span>
          <div>
            <strong>Deixe o jogo rodando até o fim</strong>
            <span className={base.muted}>Os 60 s só contam com o jogo aberto.</span>
          </div>
        </li>
      </ol>
      {!jogo.em_execucao && <p className={base.muted}>O jogo não parece estar aberto agora. Abra-o antes de iniciar.</p>}
      {erro && (
        <p role="alert" className={base.muted}>
          {erro}
        </p>
      )}
      <p className={base.muted}>Ao iniciar, você autoriza o app a ler só os tempos de cada quadro do jogo (PresentMon) por 60 s. Nada é enviado.</p>
      <div className={base.acoes}>
        <button type="button" className={`${base.botao} ${styles.botaoPrimario}`} disabled={iniciando} onClick={onIniciar}>
          Iniciar medição
        </button>
        <button type="button" className={base.botao} onClick={onCancelar}>
          Cancelar
        </button>
      </div>
    </section>
  )
}

/** Estado 3: progresso com número e texto */
export function Medindo({ tela, onParar }: { tela: Extract<TelaBenchmark, { tipo: 'medindo' }>; onParar: () => void }) {
  const p = tela.progresso
  const decorrido = p?.decorrido_s ?? 0
  const total = p?.duracao_s ?? 60
  return (
    <section className={base.card} aria-label="Medição em andamento">
      <Passos atual="medir" />
      <div className={base.gn}>
        <Loader size={14} className={styles.girando} aria-hidden="true" /> Medindo "{tela.momento === 'antes' ? 'Antes' : 'Depois'}" em {tela.jogo.nome}
      </div>
      <div className={styles.progresso} role="progressbar" aria-label="Progresso da medição" aria-valuemin={0} aria-valuemax={total} aria-valuenow={Math.min(decorrido, total)}>
        <div className={styles.progressoPreenchido} style={{ width: `${Math.min(100, (decorrido / total) * 100)}%` }} />
      </div>
      <div className={base.muted}>
        {decorrido} / {total} s
      </div>
      <div className={styles.numeros}>
        <div>
          <div className={base.muted}>Quadros lidos</div>
          <div className={styles.numero2}>{(p?.quadros ?? 0).toLocaleString('pt-BR')}</div>
        </div>
        <div>
          <div className={base.muted}>FPS agora</div>
          <div className={styles.numero2}>{p?.fps_agora == null ? '—' : fps(p.fps_agora)}</div>
        </div>
      </div>
      <GraficoFps amostras={tela.amostras} />
      <p className={base.muted}>Não feche o jogo até terminar. Se ele fechar, a medição é descartada.</p>
      <div className={base.acoes}>
        <button type="button" className={base.botao} onClick={onParar}>
          Parar e descartar
        </button>
      </div>
    </section>
  )
}

/** Estado 4: "Antes" salvo; o app não aplica nada sozinho */
export function AntesSalvo({ medicao, onOtimizacoes, onMedirDepois }: { medicao: Medicao; onOtimizacoes: () => void; onMedirDepois: () => void }) {
  return (
    <section className={base.card} aria-label="Medição concluída">
      <Passos atual="resultado" />
      <div className={base.nota}>
        <CircleCheck size={14} aria-hidden="true" />
        <div>
          Medição Antes salva: média {fps(medicao.media_fps)} FPS, 1% low {fps(medicao.low1_fps)} FPS.
        </div>
      </div>
      <h2 className={base.h2}>Agora aplique as otimizações</h2>
      <p className={base.muted}>
        Aplique os ajustes que quiser em Otimizações (com confirmação) e volte para medir o Depois, com o mesmo trecho do jogo. O resultado compara as duas.
      </p>
      <div className={base.acoes}>
        <button type="button" className={base.botao} onClick={onOtimizacoes}>
          Ir para Otimizações
        </button>
        <button type="button" className={`${base.botao} ${styles.botaoPrimario}`} onClick={onMedirDepois}>
          Medir o Depois
        </button>
      </div>
    </section>
  )
}

