import { CircleCheck, ArrowUp, ArrowDown, CircleHelp } from 'lucide-react'
import { ROTULO_SITUACAO_FAIXA, fps, type Precisao as PrecisaoDados, type SituacaoFaixa } from '../../hooks/benchmark'
import base from '../VaiRodar/VaiRodar.module.css'
import styles from './Benchmark.module.css'

function IconeSituacao({ situacao }: { situacao: SituacaoFaixa }) {
  const p = { size: 12, strokeWidth: 2, 'aria-hidden': true as const }
  if (situacao === 'dentro') return <CircleCheck {...p} />
  return situacao === 'acima' ? <ArrowUp {...p} /> : <ArrowDown {...p} />
}

/** Estado 9: o quanto a estimativa do Vai rodar? errou nos jogos que a pessoa mediu (RN26) */
export function PrecisaoDaEstimativa({ precisao }: { precisao: PrecisaoDados }) {
  if (precisao.jogos_medidos === 0) {
    return (
      <div className={base.nota}>
        <CircleHelp size={14} aria-hidden="true" />
        <div>Precisão da estimativa: ainda sem jogo da lista curada medido. Quando houver, o app mostra aqui o quanto a faixa do Vai rodar? errou.</div>
      </div>
    )
  }
  return (
    <section className={base.card} aria-label="Precisão da estimativa do Vai rodar?">
      <div className={base.eyebrow}>Precisão da estimativa do Vai rodar?</div>
      <div className={styles.resumo}>
        <div>
          <div className={base.muted}>Erro médio</div>
          <div className={styles.numero2}>{precisao.erro_medio_pct === null ? '—' : `${Math.round(precisao.erro_medio_pct)}%`}</div>
        </div>
        <div>
          <div className={base.muted}>Jogos medidos</div>
          <div className={styles.numero2}>{precisao.jogos_medidos}</div>
        </div>
        <div>
          <div className={base.muted}>Dentro da faixa</div>
          <div className={styles.numero2}>
            {precisao.dentro_da_faixa} de {precisao.jogos_medidos}
          </div>
        </div>
      </div>
      <p className={base.muted}>Estimativa, não medição: a faixa é um palpite; a medição é o que o seu PC fez.</p>
      <table className={styles.tabelaPrec}>
        <caption className={base.somenteLeitor}>Faixa estimada e FPS medido por jogo</caption>
        <thead>
          <tr>
            <th scope="col">Jogo</th>
            <th scope="col">Faixa estimada</th>
            <th scope="col">Medido</th>
            <th scope="col">Situação</th>
            <th scope="col">Erro</th>
          </tr>
        </thead>
        <tbody>
          {precisao.linhas.map(l => (
            <tr key={l.jogo_id}>
              <th scope="row">{l.jogo_nome}</th>
              <td className={styles.mono}>
                {l.faixa_min}–{l.faixa_max}
              </td>
              <td className={styles.mono}>{fps(l.medido_fps)} FPS</td>
              <td>
                <span className={`${base.chip} ${l.situacao === 'dentro' ? base.chipOk : base.chipAviso}`}>
                  <IconeSituacao situacao={l.situacao} />
                  {ROTULO_SITUACAO_FAIXA[l.situacao]}
                </span>
              </td>
              <td className={styles.mono}>{Math.round(l.erro_pct)}%</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className={base.nota}>
        <CircleHelp size={14} aria-hidden="true" />
        <div>O erro guardado fica só neste PC e aparece no Vai rodar? dos jogos que você mediu.</div>
      </div>
    </section>
  )
}
