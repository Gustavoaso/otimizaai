import type { ReactNode } from 'react'
import type { Nivel } from './regras-detalhe'
import { INDISPONIVEL } from '../../hooks/leitura'
import styles from './Detalhe.module.css'

export const ROTULO_NIVEL: Record<Nivel, string> = { ok: 'Normal', warn: 'Atenção', crit: 'Crítico' }

export const COR_NIVEL: Record<Nivel, string> = {
  ok: 'var(--ok)',
  warn: 'var(--warn)',
  crit: 'var(--crit)',
}

interface TelaDetalheProps {
  carregado: boolean
  erro: boolean
  children: () => ReactNode
  // Telas no padrão "Instrumento" (mockup R2): cabeçalho próprio, sem rolagem e com as medidas do mockup
  cabecalho?: ReactNode
}

// Estados comuns das telas de detalhe: carregando, coleta indisponível e conteúdo
export function TelaDetalhe({ carregado, erro, children, cabecalho }: TelaDetalheProps) {
  return (
    <div className={`${styles.tela} ${cabecalho ? styles.instrumento : ''}`}>
      {cabecalho}
      {erro && (
        <p className={styles.alerta} role="alert">
          {carregado
            ? 'A coleta falhou: os valores são da última leitura. Ela tenta de novo sozinha; se não voltar em cerca de um minuto, feche e abra o app.'
            : 'Métricas indisponíveis: a coleta não respondeu. Ela tenta de novo sozinha; se não voltar em cerca de um minuto, feche e abra o app.'}
        </p>
      )}
      {!carregado && !erro && (
        <p className={styles.nota} role="status">
          Carregando métricas…
        </p>
      )}
      {carregado && children()}
    </div>
  )
}

export interface Dado {
  rotulo: string
  valor: string | null // null = o sistema não entrega
  nivel?: Nivel | null
}

export function FaixaDados({ dados }: { dados: Dado[] }) {
  return (
    <dl className={styles.faixa}>
      {dados.map(({ rotulo, valor, nivel }) => (
        <div key={rotulo} className={styles.item}>
          <dt className={styles.rotulo}>{rotulo}</dt>
          <dd className={valor === null ? styles.ausente : styles.valor}>{valor ?? INDISPONIVEL}</dd>
          {valor !== null && nivel && (
            // Estado em texto, não só em cor (RN13)
            <dd className={styles.nivel} style={{ color: COR_NIVEL[nivel] }}>
              {ROTULO_NIVEL[nivel]}
            </dd>
          )}
        </div>
      ))}
    </dl>
  )
}

export function Secao({ titulo, children }: { titulo: string; children: ReactNode }) {
  return (
    <section className={styles.secao}>
      <h2 className={styles.titulo}>{titulo}</h2>
      {children}
    </section>
  )
}

export function Tabela({ colunas, linhas }: { colunas: string[]; linhas: string[][] }) {
  return (
    <div className={styles.rolagem}>
      <table className={styles.tabela}>
        <thead>
          <tr>
            {colunas.map((coluna) => (
              <th key={coluna}>{coluna}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {linhas.map((linha, indice) => (
            // Chave pela posição: as células mudam a cada coleta
            <tr key={indice}>
              {linha.map((celula, i) => (
                <td key={colunas[i]}>{celula}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

export function Alerta({ texto }: { texto: string | null }) {
  return texto ? (
    <p className={styles.alerta} role="alert">
      {texto}
    </p>
  ) : null
}

/** Erro técnico do sistema, em fonte mono pequena, para quem precisa diagnosticar (RN14d) */
export function DetalheTecnico({ texto }: { texto?: string | null | undefined }) {
  if (!texto) return null
  return <p className={styles.detalheTecnico}>Detalhe técnico: {texto}</p>
}

export function Nota({ children }: { children: ReactNode }) {
  return <p className={styles.nota}>{children}</p>
}
