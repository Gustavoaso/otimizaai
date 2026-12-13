import { useState } from 'react'
import { CircleDashed, Folder, Lock } from 'lucide-react'
import type { Entrada } from '../../hooks/explorar'
import { formatarBytes, formatarInteiro, haQuantoTempo, montarMapa, type Peca } from './regras-explorar'
import { podeAbrir } from './ListaPastas'
import styles from './ExplorarDisco.module.css'

interface Props {
  entradas: Entrada[]
  proporcao: number
  selecionado: number | null
  aoSelecionar: (id: number | null) => void
  aoAbrir: (id: number) => void
}

// Abaixo disto (em % do mapa) a peça é pequena demais para escrever o nome
const MIN_LARGURA = 14
const MIN_ALTURA = 11

function rotuloDaPeca(peca: Peca) {
  if (peca.tipo === 'nao-analisada') return 'Não analisado'
  const e = peca.entrada as Entrada
  if (peca.tipo === 'sem-acesso') return `${e.nome}: sem acesso`
  return `${e.nome}, ${formatarBytes(e.bytes)}, ${Math.round(e.percentual)}%`
}

export function MapaPastas({ entradas, proporcao, selecionado, aoSelecionar, aoAbrir }: Props) {
  const pecas = montarMapa(entradas, proporcao)
  const [dica, setDica] = useState<Peca | null>(null)
  const agora = new Date()

  return (
    <div className={styles.mapa} style={{ aspectRatio: String(proporcao) }} role="group" aria-label="Mapa de tamanhos da pasta">
      {pecas.map((peca) => {
        const e = peca.entrada
        const grande = peca.w * proporcao >= MIN_LARGURA && peca.h >= MIN_ALTURA
        const posicao = { left: `${peca.x}%`, top: `${peca.y}%`, width: `${peca.w}%`, height: `${peca.h}%` }
        if (peca.tipo !== 'lida') {
          const Icone = peca.tipo === 'sem-acesso' ? Lock : CircleDashed
          return (
            <div key={e?.id ?? 'nao-analisado'} className={`${styles.peca} ${styles.pecaSemLeitura}`} style={posicao} role="img" aria-label={rotuloDaPeca(peca)}>
              {grande && (
                <b>
                  <Icone size={12} strokeWidth={1.5} aria-hidden="true" />
                  {peca.tipo === 'sem-acesso' ? 'Sem acesso' : 'Não analisado'}
                </b>
              )}
            </div>
          )
        }
        const entrada = e as Entrada
        const sel = selecionado === entrada.id
        const mistura = Math.max(10, 52 - peca.posicao * 6)
        return (
          <button
            key={entrada.id}
            type="button"
            className={`${styles.peca} ${sel ? styles.pecaSel : ''}`}
            style={{ ...posicao, backgroundColor: `color-mix(in srgb, var(--control-border) ${mistura}%, var(--surface))` }}
            aria-label={rotuloDaPeca(peca)}
            disabled={!podeAbrir(entrada)}
            onClick={() => aoAbrir(entrada.id as number)}
            onMouseEnter={() => { aoSelecionar(entrada.id); setDica(peca) }}
            onFocus={() => { aoSelecionar(entrada.id); setDica(peca) }}
            onMouseLeave={() => setDica(null)}
            onBlur={() => setDica(null)}
          >
            {grande && (
              <>
                <b>
                  <Folder size={12} strokeWidth={1.5} aria-hidden="true" />
                  {entrada.nome}
                </b>
                <span className={styles.pecaDado}>
                  {entrada.situacao === 'parcial' ? '≥ ' : ''}
                  {formatarBytes(entrada.bytes)} · {Math.round(entrada.percentual)}%
                </span>
              </>
            )}
          </button>
        )
      })}
      {dica?.entrada && (
        <div
          className={styles.dica}
          role="tooltip"
          style={{ left: `${Math.min(dica.x + 2, 55)}%`, top: `${Math.min(dica.y + dica.h / 2, 72)}%` }}
        >
          <b>{dica.entrada.nome}</b> ·{' '}
          <span className={styles.mono}>
            {formatarBytes(dica.entrada.bytes)} · {Math.round(dica.entrada.percentual)}%
          </span>
          <br />
          <span className={styles.muted}>
            {formatarInteiro(dica.entrada.itens)} itens
            {dica.entrada.modificado !== null && ` · modificado ${haQuantoTempo(dica.entrada.modificado, agora)}`}
          </span>
          <br />
          <span className={styles.muted}>Clique para entrar na pasta</span>
        </div>
      )}
    </div>
  )
}
