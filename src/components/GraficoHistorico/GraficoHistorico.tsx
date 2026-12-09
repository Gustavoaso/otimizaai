import { useState, type MouseEvent } from 'react'
import { AreaSvg } from '../AreaSvg/AreaSvg'
import { useSerieHistorica } from '../../hooks/useSerieHistorica'
import { JANELA_SEGUNDOS, separarTrechos, topoDaEscala } from '../Detalhe/regras-detalhe'
import styles from './GraficoHistorico.module.css'

const LARGURA = 600
const ALTURA = 100

interface Props {
  titulo: string
  tipo: string // nome gravado em historico/gravacao.rs
  unidade: string
  cor: string
  maximo?: number // sem máximo, a escala acompanha o maior valor
  indisponivel?: string | undefined // motivo, quando o sistema não entrega o dado
}

function formatarValor(valor: number, unidade: string) {
  return `${valor.toFixed(unidade === 'Mbps' ? 2 : 0)}${unidade === '%' ? '' : ' '}${unidade}`
}

export function GraficoHistorico({ titulo, tipo, unidade, cor, maximo, indisponivel }: Props) {
  const serie = useSerieHistorica(tipo, JANELA_SEGUNDOS)
  const [posicao, setPosicao] = useState<number | null>(null) // 0 a 1 na largura do gráfico

  const pontos = serie.estado === 'pronto' ? serie.pontos : []
  const inicio = serie.estado === 'pronto' ? serie.lidoEm - JANELA_SEGUNDOS : 0
  const maiorValor = pontos.reduce((maior, p) => Math.max(maior, p.valor), 0)
  const topo = maximo ?? topoDaEscala(maiorValor)
  const fracaoX = (timestamp: number) => Math.min(1, Math.max(0, (timestamp - inicio) / JANELA_SEGUNDOS))

  let aviso: string | null = null
  if (serie.estado === 'carregando') aviso = 'Carregando histórico…'
  else if (serie.estado === 'indisponivel') {
    aviso = 'Histórico indisponível: não foi possível ler o banco local. Feche e abra o app.'
  } else if (pontos.length < 2) {
    aviso = indisponivel ?? 'Sem histórico ainda: aguarde alguns segundos de coleta.'
  }

  const selecionado =
    posicao === null
      ? null
      : pontos.reduce<(typeof pontos)[number] | null>(
          (perto, p) =>
            !perto || Math.abs(fracaoX(p.timestamp) - posicao) < Math.abs(fracaoX(perto.timestamp) - posicao)
              ? p
              : perto,
          null,
        )

  const aoMover = (evento: MouseEvent<HTMLDivElement>) => {
    const caixa = evento.currentTarget.getBoundingClientRect()
    if (caixa.width > 0) setPosicao((evento.clientX - caixa.left) / caixa.width)
  }

  return (
    <section className={styles.cartao} aria-label={`${titulo}, últimos 5 min`}>
      <div className={styles.cabecalho}>
        <h2 className={styles.titulo}>{titulo} — últimos 5 min</h2>
        {!aviso && (
          <span className={styles.pico}>
            pico {formatarValor(maiorValor, unidade)} · escala 0–{topo}
            {unidade === '%' ? '' : ' '}
            {unidade}
          </span>
        )}
      </div>

      {aviso ? (
        <p className={styles.aviso}>{aviso}</p>
      ) : (
        <>
          <div
            className={styles.area}
            data-testid={`grafico-${tipo}`}
            onMouseMove={aoMover}
            onMouseLeave={() => setPosicao(null)}
          >
            <AreaSvg
              segmentos={separarTrechos(pontos).map((trecho) =>
                trecho.map(
                  (p) => [fracaoX(p.timestamp) * LARGURA, ALTURA - (Math.min(p.valor, topo) / topo) * ALTURA] as const,
                ),
              )}
              largura={LARGURA}
              altura={ALTURA}
              cor={cor}
              className={styles.svg}
            />
            {selecionado && (
              <div
                role="tooltip"
                className={styles.dica}
                style={{ left: `${fracaoX(selecionado.timestamp) * 100}%` }}
              >
                {formatarValor(selecionado.valor, unidade)} ·{' '}
                {new Date(selecionado.timestamp * 1000).toLocaleTimeString('pt-BR', { hour12: false })}
              </div>
            )}
          </div>
          <div className={styles.eixo} aria-hidden="true">
            {['−5:00', '−4:00', '−3:00', '−2:00', '−1:00', 'agora'].map((marca) => (
              <span key={marca}>{marca}</span>
            ))}
          </div>
        </>
      )}
    </section>
  )
}
