import { useId } from 'react'
import type { LucideIcon } from 'lucide-react'
import { topoDaEscala } from '../../components/Detalhe/regras-detalhe'
import { useSerieHistorica } from '../../hooks/useSerieHistorica'
import { useSerieHoras } from '../../hooks/useSerieHoras'
import {
  ALTURA_GRAFICO,
  LARGURA_GRAFICO,
  caminhoArea,
  caminhoLinha,
  estatisticasDasHoras,
  estatisticasDe,
  horaDoPico,
  montarDados,
  numero,
  pontosDasHoras,
  pontosNaJanela,
  rotulosEixoY,
  type DadosGrafico,
  type Estatisticas,
  type JanelaGrafico,
} from './regras-visao-geral'
import styles from './GraficoVisaoGeral.module.css'

export interface AbaGrafico {
  id: string
  rotulo: string
  Icone: LucideIcon
  /** Nome gravado em historico/gravacao.rs */
  tipo: string
  unidade: '%' | 'Mbps'
}

type PropsPainel = Omit<Props, 'abas' | 'aoEscolherAba'>

interface Cabecalho {
  /** Número grande e unidade pequena; null = sem leitura agora */
  valor: { texto: string; unidade: string } | null
  semLeitura: string
  detalhe: string | null
}

interface Props {
  // Sem abas (Detalhe da CPU, mockup R2) o cartão mostra só o gráfico da aba ativa
  abas?: AbaGrafico[]
  abaAtiva: AbaGrafico
  aoEscolherAba?: (id: string) => void
  janela: JanelaGrafico
  cabecalho: Cabecalho
}

type Estado = 'carregando' | 'indisponivel' | 'pronto'

interface Painel {
  estado: Estado
  dados: DadosGrafico | null
  estatisticas: Estatisticas | null
  fim: number
}

const BURACO_HORAS_SEGUNDOS = 5400 // hora que falta (app fechado) interrompe a linha

function formatarValor(valor: number, unidade: '%' | 'Mbps') {
  return unidade === '%' ? `${numero(Math.round(valor), 0)}%` : `${numero(valor, 1)} Mbps`
}

// Janelas de até 1 h: pontos do banco, dobrando o período para a linha tracejada do período anterior
function usePainelHistorico(aba: AbaGrafico, janela: JanelaGrafico): Painel {
  const serie = useSerieHistorica(aba.tipo, janela.segundos * 2, janela.releituraMs)
  if (serie.estado !== 'pronto') return { estado: serie.estado, dados: null, estatisticas: null, fim: 0 }
  const fim = serie.lidoEm
  const atuais = pontosNaJanela(serie.pontos, fim, janela.segundos)
  const anteriores = pontosNaJanela(serie.pontos, fim, janela.segundos, janela.segundos)
  const topoFixo = aba.unidade === '%' ? 100 : null
  return {
    estado: 'pronto',
    dados: montarDados(atuais, anteriores, fim, janela.segundos, topoFixo, 15, topoDaEscala),
    estatisticas: estatisticasDe(atuais),
    fim,
  }
}

// Janela de 24 h: uma média por hora; o histórico não guarda o período anterior (RN02)
function usePainelHoras(aba: AbaGrafico, janela: JanelaGrafico, ativo: boolean): Painel {
  const serie = useSerieHoras(aba.tipo, ativo, janela.releituraMs)
  if (serie.estado !== 'pronto') return { estado: serie.estado, dados: null, estatisticas: null, fim: 0 }
  const fim = serie.lidoEm
  const atuais = pontosDasHoras(serie.horas).filter((p) => p.timestamp > fim - janela.segundos - 3600)
  const topoFixo = aba.unidade === '%' ? 100 : null
  return {
    estado: 'pronto',
    dados: montarDados(atuais, [], fim, janela.segundos, topoFixo, BURACO_HORAS_SEGUNDOS, topoDaEscala),
    estatisticas: estatisticasDasHoras(serie.horas),
    fim,
  }
}

function Painel24h(props: PropsPainel) {
  return <CorpoPainel {...props} painel={usePainelHoras(props.abaAtiva, props.janela, true)} />
}

function PainelCurto(props: PropsPainel) {
  return <CorpoPainel {...props} painel={usePainelHistorico(props.abaAtiva, props.janela)} />
}

function CorpoPainel({ abaAtiva, janela, cabecalho, painel }: PropsPainel & { painel: Painel }) {
  const gradienteId = useId()
  const { dados, estatisticas } = painel
  const em24h = janela.id === '24h'

  let aviso: string | null = null
  if (painel.estado === 'carregando') aviso = 'Carregando histórico…'
  else if (painel.estado === 'indisponivel') aviso = 'Histórico indisponível: não foi possível ler o banco local. Feche e abra o app.'
  else if (dados?.semLinha) aviso = 'Sem histórico ainda: aguarde alguns segundos de coleta.'

  const temAnterior = !!janela.anterior && !!dados && dados.anterior.some((t) => t.length > 1)
  const resumo = estatisticas
    ? `${abaAtiva.rotulo}, ${janela.rotulo}: média ${formatarValor(estatisticas.media, abaAtiva.unidade)}, pico ${formatarValor(estatisticas.pico, abaAtiva.unidade)}`
    : `${abaAtiva.rotulo}, ${janela.rotulo}`
  const eixoY = rotulosEixoY(dados?.topo ?? (abaAtiva.unidade === '%' ? 100 : 1), abaAtiva.unidade)
  const unidadeEstat = (v: number) => formatarValor(v, abaAtiva.unidade)

  return (
    <div className={styles.painel} role="tabpanel" aria-label={`${abaAtiva.rotulo}, ${janela.rotulo}`}>
      <div className={styles.cch}>
        {cabecalho.valor ? (
          <div className={styles.v}>
            {cabecalho.valor.texto}
            <small>{cabecalho.valor.unidade}</small>
          </div>
        ) : (
          <div className={`${styles.v} ${styles.vSem}`}>{cabecalho.semLeitura}</div>
        )}
        {cabecalho.detalhe && <div className={styles.d}>{cabecalho.detalhe}</div>}
        <div className={styles.lgd}>
          <span>
            <i />
            Agora
          </span>
          {janela.anterior && (
            <span>
              <i className={styles.pontilhada} />
              {janela.anterior}
            </span>
          )}
        </div>
      </div>

      <div className={styles.plot} data-testid={`grafico-${abaAtiva.tipo}`} role="img" aria-label={resumo}>
        <div className={styles.yl} aria-hidden="true">
          {eixoY.map((r, i) => (
            <span key={i}>{r}</span>
          ))}
        </div>
        {aviso ? (
          <p className={styles.aviso}>{aviso}</p>
        ) : (
          dados && (
            <div className={styles.bc}>
              <svg viewBox={`0 0 ${LARGURA_GRAFICO} ${ALTURA_GRAFICO}`} preserveAspectRatio="none" aria-hidden="true">
                <defs>
                  <linearGradient id={gradienteId} x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0" className={styles.g0} />
                    <stop offset="1" className={styles.g1} />
                  </linearGradient>
                </defs>
                {temAnterior && <path d={caminhoLinha(dados.anterior)} className={styles.pl} vectorEffect="non-scaling-stroke" />}
                <path d={caminhoArea(dados.atual)} fill={`url(#${gradienteId})`} />
                <path d={caminhoLinha(dados.atual)} className={styles.ln} vectorEffect="non-scaling-stroke" />
              </svg>
              {dados.ponta && <i className={styles.ed} style={{ left: `${dados.ponta[0]}%`, top: `${(dados.ponta[1] / ALTURA_GRAFICO) * 100}%` }} />}
            </div>
          )
        )}
      </div>
      <div className={styles.xl} aria-hidden="true">
        {janela.marcas.map((m) => (
          <span key={m}>{m}</span>
        ))}
      </div>

      <div className={styles.stats}>
        <div>
          Média<b>{estatisticas ? unidadeEstat(estatisticas.media) : '—'}</b>
        </div>
        <div>
          Pico<b>{estatisticas ? unidadeEstat(estatisticas.pico) : '—'}</b>
        </div>
        <div title={em24h ? 'O histórico de 24 h guarda só a média e o máximo de cada hora' : undefined}>
          Mínimo<b>{estatisticas ? (estatisticas.minimo !== null ? unidadeEstat(estatisticas.minimo) : 'n/d') : '—'}</b>
        </div>
        <div title={em24h ? 'Hora cheia em que ocorreu o pico' : undefined}>
          Pico às<b>{estatisticas ? horaDoPico(estatisticas.picoEm, em24h) : '—'}</b>
        </div>
      </div>
    </div>
  )
}

export function GraficoVisaoGeral({ abas, abaAtiva, aoEscolherAba, janela, cabecalho }: Props) {
  const Painel = janela.id === '24h' ? Painel24h : PainelCurto
  return (
    <section className={`${styles.card} ${styles.cc}`} aria-label="Gráfico de uso">
      {abas && (
      <div className={styles.tabs} role="tablist" aria-label="Componente do gráfico">
        {abas.map(({ id, rotulo, Icone }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={id === abaAtiva.id}
            className={`${styles.tab} ${id === abaAtiva.id ? styles.tabAtiva : ''}`}
            onClick={() => aoEscolherAba?.(id)}
          >
            <Icone size={15} strokeWidth={1.9} aria-hidden="true" />
            {rotulo}
          </button>
        ))}
      </div>
      )}
      <Painel abaAtiva={abaAtiva} janela={janela} cabecalho={cabecalho} />
    </section>
  )
}
