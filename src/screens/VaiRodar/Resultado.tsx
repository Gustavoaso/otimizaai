import { AppWindow, CircleCheck, CircleHelp, CircleX, Cpu, Gpu, HardDrive, MemoryStick, Monitor, TriangleAlert } from 'lucide-react'
import {
  ROTULO_RESULTADO,
  ROTULO_VEREDITO,
  type Avaliacao,
  type Criterio,
  type ResultadoCriterio,
  type Veredito,
} from '../../hooks/jogos'
import styles from './VaiRodar.module.css'

const ICONE_CRITERIO: Record<Criterio['id'], React.ReactNode> = {
  cpu: <Cpu size={14} aria-hidden="true" />,
  gpu: <Gpu size={14} aria-hidden="true" />,
  vram: <Monitor size={14} aria-hidden="true" />,
  ram: <MemoryStick size={14} aria-hidden="true" />,
  disco: <HardDrive size={14} aria-hidden="true" />,
  so: <AppWindow size={14} aria-hidden="true" />,
}

const CLASSE_VEREDITO: Record<Veredito, string> = {
  roda: `${styles.ok}`,
  roda_com_ajustes: `${styles.aviso}`,
  provavelmente_nao_roda: `${styles.critico}`,
  nao_sei_avaliar: `${styles.neutro}`,
}

function IconeVeredito({ veredito, tamanho }: { veredito: Veredito; tamanho: number }) {
  const props = { size: tamanho, strokeWidth: 1.75, 'aria-hidden': true as const }
  if (veredito === 'roda') return <CircleCheck {...props} />
  if (veredito === 'roda_com_ajustes') return <TriangleAlert {...props} />
  if (veredito === 'provavelmente_nao_roda') return <CircleX {...props} />
  return <CircleHelp {...props} />
}

const CHIP: Record<ResultadoCriterio, { classe: string; icone: (p: object) => React.ReactNode }> = {
  atende_recomendado: { classe: `${styles.chipOk}`, icone: p => <CircleCheck {...p} /> },
  so_minimo: { classe: `${styles.chipAviso}`, icone: p => <TriangleAlert {...p} /> },
  abaixo_minimo: { classe: `${styles.chipCritico}`, icone: p => <CircleX {...p} /> },
  nao_sei_avaliar: { classe: `${styles.chipNeutro}`, icone: p => <CircleHelp {...p} /> },
  nao_lido: { classe: `${styles.chipNeutro}`, icone: p => <CircleHelp {...p} /> },
}

function ChipResultado({ resultado }: { resultado: ResultadoCriterio }) {
  const { classe, icone } = CHIP[resultado]
  return (
    <span className={`${styles.chip} ${classe}`}>
      {icone({ size: 12, strokeWidth: 2, 'aria-hidden': true })}
      {ROTULO_RESULTADO[resultado]}
    </span>
  )
}

// Sempre os três degraus visíveis; o do veredito fica marcado e os outros apagados
const SEMAFORO: { veredito: Veredito; rotulo: string }[] = [
  { veredito: 'roda', rotulo: 'Roda' },
  { veredito: 'roda_com_ajustes', rotulo: 'Roda com ajustes' },
  { veredito: 'provavelmente_nao_roda', rotulo: 'Provavelmente não roda' },
]

export function Semaforo({ veredito }: { veredito: Veredito | null }) {
  const rotulo = veredito && veredito !== 'nao_sei_avaliar' ? `Semáforo: ${ROTULO_VEREDITO[veredito]}` : 'Semáforo sem resultado'
  return (
    <div className={styles.semaforo} role="img" aria-label={rotulo}>
      {SEMAFORO.map(s => {
        const ligado = s.veredito === veredito
        return (
          <div key={s.veredito} className={`${styles.degrau} ${ligado ? `${styles.degrauLigado} ${CLASSE_VEREDITO[s.veredito]}` : ''}`}>
            <IconeVeredito veredito={s.veredito} tamanho={16} />
            {s.rotulo}
          </div>
        )
      })}
    </div>
  )
}

export function TabelaCriterios({ criterios }: { criterios: Criterio[] }) {
  return (
    <table className={styles.tabela}>
      <caption className={styles.somenteLeitor}>Critérios comparados com o seu computador</caption>
      <thead>
        <tr>
          <th scope="col">Critério</th>
          <th scope="col">Seu PC</th>
          <th scope="col">Mínimo</th>
          <th scope="col">Recomendado</th>
          <th scope="col">Resultado</th>
        </tr>
      </thead>
      <tbody>
        {criterios.map(c => {
          const limite = c.resultado === 'so_minimo' ? styles.linhaAviso : c.resultado === 'abaixo_minimo' ? styles.linhaCritica : ''
          return (
            <tr key={c.id} className={limite}>
              <th scope="row" className={styles.criterio}>
                <span className={styles.nomeCriterio}>
                  {ICONE_CRITERIO[c.id]}
                  {c.rotulo}
                </span>
              </th>
              <td className={styles.seuPc}>
                {c.seu_pc ?? '—'}
                {c.detalhe && <span className={styles.sub}>{c.detalhe}</span>}
              </td>
              <td className={styles.requisito}>{c.minimo}</td>
              <td className={`${styles.requisito} ${styles.requisitoRec}`}>{c.recomendado}</td>
              <td className={styles.resultado}>
                <ChipResultado resultado={c.resultado} />
              </td>
            </tr>
          )
        })}
      </tbody>
    </table>
  )
}

/** Veredito em destaque, semáforo e, só para jogo da lista curada, a faixa rotulada */
export function Veredicto({ avaliacao }: { avaliacao: Avaliacao }) {
  const { veredito, faixa_fps: faixa } = avaliacao
  return (
    <>
      <div className={styles.veredito}>
        <div className={`${styles.selo} ${CLASSE_VEREDITO[veredito]}`}>
          <IconeVeredito veredito={veredito} tamanho={26} />
        </div>
        <div>
          <div className={styles.vt}>{ROTULO_VEREDITO[veredito]}</div>
          <div className={styles.muted}>{avaliacao.resumo}</div>
        </div>
      </div>
      <Semaforo veredito={veredito} />
      {faixa && (
        <div className={styles.faixa}>
          <div>
            <div className={styles.eyebrow}>Faixa estimada · {faixa.contexto}</div>
            <div className={styles.faixaValor}>
              {faixa.min} a {faixa.max} FPS
            </div>
          </div>
          <div>
            <div>Confiança {faixa.confianca}</div>
            <div className={styles.muted}>estimativa, não medição</div>
          </div>
        </div>
      )}
    </>
  )
}
