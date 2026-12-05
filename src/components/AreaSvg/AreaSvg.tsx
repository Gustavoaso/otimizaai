import { useId } from 'react'

export type Ponto = readonly [x: number, y: number]

interface Props {
  segmentos: Ponto[][] // cada segmento é um trecho contínuo, em coordenadas do viewBox
  largura: number
  altura: number
  cor: string
  className: string | undefined
}

// Área com gradiente e linha, usada no card do Dashboard e nos gráficos de 5 min
export function AreaSvg({ segmentos, largura, altura, cor, className }: Props) {
  const gradienteId = useId()

  return (
    <svg
      viewBox={`0 0 ${largura} ${altura}`}
      preserveAspectRatio="none"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={gradienteId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={cor} stopOpacity="0.3" />
          <stop offset="100%" stopColor={cor} stopOpacity="0" />
        </linearGradient>
      </defs>
      {segmentos.map((segmento) => {
        const primeiro = segmento[0]
        const ultimo = segmento[segmento.length - 1]
        if (!primeiro || !ultimo) return null
        const linha = segmento.map(([x, y]) => `${x},${y}`).join(' ')
        return (
          <g key={primeiro[0]}>
            <path
              d={`M ${primeiro[0]},${altura} L ${linha} L ${ultimo[0]},${altura} Z`}
              fill={`url(#${gradienteId})`}
            />
            <polyline
              points={linha}
              fill="none"
              stroke={cor}
              strokeWidth="1.5"
              strokeLinecap="round"
              strokeLinejoin="round"
              vectorEffect="non-scaling-stroke"
            />
          </g>
        )
      })}
    </svg>
  )
}
