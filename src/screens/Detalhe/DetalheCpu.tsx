import { useState } from 'react'
import { Cpu } from 'lucide-react'
import { Alerta, DetalheTecnico, Nota, TelaDetalhe } from '../../components/Detalhe/Detalhe'
import { alertaTermico, nivelDe, type Nivel } from '../../components/Detalhe/regras-detalhe'
import { CabecalhoInstrumento } from '../../components/Instrumento/CabecalhoInstrumento'
import { ChipEstado } from '../../components/Instrumento/ChipEstado'
import { Segmentos } from '../../components/Instrumento/Segmentos'
import { useLimiares } from '../../hooks/limiares'
import { INDISPONIVEL } from '../../hooks/leitura'
import { useMetricas } from '../../hooks/metricas'
import { textoSemTemperatura, textoSemUsoCpu } from '../../hooks/motivos'
import { GraficoVisaoGeral, type AbaGrafico } from '../Dashboard/GraficoVisaoGeral'
import {
  INTERVALO_COLETA_S,
  JANELAS,
  JANELA_5_MIN,
  JANELA_INICIAL,
  numero,
  threadsAtivas,
} from '../Dashboard/regras-visao-geral'
import styles from './DetalheCpu.module.css'

const ABA_CPU: AbaGrafico = { id: 'cpu', rotulo: 'CPU', Icone: Cpu, tipo: 'cpu_uso', unidade: '%' }
const TEXTO_NIVEL: Record<Nivel, string> = { ok: 'Normal', warn: 'Atenção', crit: 'Crítico' }

// Normal não leva chip (como no mockup); atenção e crítico dizem o estado por extenso (RN13)
function EstadoEmTexto({ nivel }: { nivel: Nivel | null }) {
  return nivel === 'warn' || nivel === 'crit' ? <ChipEstado nivel={nivel} texto={TEXTO_NIVEL[nivel]} /> : null
}

function Linha({ rotulo, children }: { rotulo: string; children: React.ReactNode }) {
  return (
    <div className={styles.r}>
      <dt>{rotulo}</dt>
      <dd>{children}</dd>
    </div>
  )
}

export function DetalheCpu({ onNavegar }: { onNavegar?: (id: string) => void } = {}) {
  const { metrica, erro } = useMetricas().cpu
  const { limiares } = useLimiares()
  const [janelaIdx, setJanelaIdx] = useState(JANELA_INICIAL)
  const janela = JANELAS[janelaIdx] ?? JANELA_5_MIN

  return (
    <TelaDetalhe
      carregado={metrica !== null}
      erro={erro}
      cabecalho={
        <CabecalhoInstrumento
          titulo="CPU"
          // PREMISSA: a coleta não entrega o modelo da CPU (MetricaCpu); sem inventar, a tela diz isso
          subtitulo="Modelo sem leitura"
          coleta={erro ? 'Coleta sem resposta' : `Coleta a cada ${INTERVALO_COLETA_S} s`}
          janelas={JANELAS}
          janelaAtiva={janelaIdx}
          aoEscolherJanela={setJanelaIdx}
          aoVoltar={onNavegar && (() => onNavegar('visao-geral'))}
          rotuloVoltar="Voltar para a Visão Geral"
        />
      }
    >
      {() => {
        if (!metrica) return null
        const temperatura = metrica.temperatura_c
        const nivelUso = nivelDe(metrica.uso_total, limiares.cpuUso)
        const nivelTemp = nivelDe(temperatura, limiares.cpuTemperatura)
        const semUso = metrica.uso_total === null
        const usoTexto = semUso ? null : `${metrica.uso_total?.toFixed(0)}%`
        const cabecalhoGrafico = {
          valor: semUso ? null : { texto: metrica.uso_total?.toFixed(0) ?? '', unidade: '%' },
          semLeitura: INDISPONIVEL,
          // PREMISSA: thread ativa = núcleo lógico com pelo menos 1% de uso na leitura atual
          detalhe: `${threadsAtivas(metrica.uso_por_nucleo)} de ${metrica.num_nucleos_logicos} threads ativas`,
        }
        return (
          <>
            <Alerta texto={alertaTermico('CPU', temperatura, limiares.cpuTemperatura)} />
            <div className={styles.cg}>
              <GraficoVisaoGeral abaAtiva={ABA_CPU} janela={janela} cabecalho={cabecalhoGrafico} />

              <section className={`${styles.card} ${styles.kv}`} aria-label="Dados da CPU">
                <dl className={styles.dados}>
                  <Linha rotulo="Uso">
                    {usoTexto ? <b>{usoTexto}</b> : <ChipEstado nivel="neutro" texto={INDISPONIVEL} />}
                    <EstadoEmTexto nivel={nivelUso} />
                  </Linha>
                  <Linha rotulo="Frequência">
                    {metrica.frequencia_mhz > 0 ? <b>{`${numero(metrica.frequencia_mhz / 1000, 2)} GHz`}</b> : <ChipEstado nivel="neutro" texto={INDISPONIVEL} />}
                  </Linha>
                  {/* A coleta não entrega a frequência base e máxima */}
                  <Linha rotulo="Base / máx.">
                    <ChipEstado nivel="neutro" texto={INDISPONIVEL} />
                  </Linha>
                  <Linha rotulo="Núcleos / threads">
                    <b>
                      {metrica.num_nucleos_fisicos || '—'} / {metrica.num_nucleos_logicos}
                    </b>
                  </Linha>
                  <Linha rotulo="Temperatura">
                    {temperatura === null ? <ChipEstado nivel="neutro" texto={INDISPONIVEL} /> : <b>{`${temperatura.toFixed(0)} °C`}</b>}
                    <EstadoEmTexto nivel={nivelTemp} />
                  </Linha>
                </dl>
                <div className={styles.fx}>
                  {temperatura === null && <Nota>{textoSemTemperatura('CPU', metrica.temperatura_motivo)}</Nota>}
                  {semUso && <Nota>{textoSemUsoCpu(metrica.uso_motivo)}</Nota>}
                  {semUso && <DetalheTecnico texto={metrica.uso_detalhe_tecnico} />}
                  {metrica.uso_fonte === 'wmi' && !semUso && (
                    <Nota>O uso da CPU vem da leitura alternativa do Windows (WMI): a leitura padrão não respondeu neste computador.</Nota>
                  )}
                </div>
              </section>

              <div className={styles.lower}>
                <section className={styles.card} aria-label="Threads">
                  <h2>
                    Threads<span>uso por thread</span>
                  </h2>
                  {metrica.uso_por_nucleo.length === 0 ? (
                    <Nota>{semUso ? textoSemUsoCpu(metrica.uso_motivo) : 'Indisponível: o sistema não informa o uso por núcleo.'}</Nota>
                  ) : (
                    <ul className={styles.tg}>
                      {metrica.uso_por_nucleo.map((uso, indice) => {
                        const nivel = nivelDe(uso, limiares.cpuUso)
                        return (
                          <li key={indice}>
                            <span>T{indice}</span>
                            {/* Estado por extenso no rótulo da barra (RN13) */}
                            <Segmentos pct={uso} total={16} tamanho="thread" rotulo={`T${indice}: ${uso.toFixed(0)}%${nivel ? `, ${TEXTO_NIVEL[nivel]}` : ''}`} />
                            <b>{uso.toFixed(0)}%</b>
                          </li>
                        )
                      })}
                    </ul>
                  )}
                </section>

                <section className={styles.card} aria-label="Processos">
                  <h2>
                    Processos<span>CPU</span>
                  </h2>
                  {/* A coleta não mede o uso de CPU por processo */}
                  <Nota>{INDISPONIVEL}: o app ainda não coleta o uso de CPU por processo.</Nota>
                </section>
              </div>
            </div>
          </>
        )
      }}
    </TelaDetalhe>
  )
}
