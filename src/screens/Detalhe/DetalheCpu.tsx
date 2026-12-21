import { Alerta, COR_NIVEL, DetalheTecnico, FaixaDados, ROTULO_NIVEL, Secao, Nota, TelaDetalhe } from '../../components/Detalhe/Detalhe'
import { GraficoHistorico } from '../../components/GraficoHistorico/GraficoHistorico'
import { useMetricas } from '../../hooks/metricas'
import { useLimiares } from '../../hooks/limiares'
import { textoSemTemperatura, textoSemUsoCpu } from '../../hooks/motivos'
import { alertaTermico, nivelDe } from '../../components/Detalhe/regras-detalhe'
import styles from './DetalheCpu.module.css'

export function DetalheCpu() {
  const { metrica, erro } = useMetricas().cpu
  const { limiares } = useLimiares()

  return (
    <TelaDetalhe carregado={metrica !== null} erro={erro}>
      {() => {
        if (!metrica) return null
        const temperatura = metrica.temperatura_c
        const nivelUso = nivelDe(metrica.uso_total, limiares.cpuUso)
        const nivelTemp = nivelDe(temperatura, limiares.cpuTemperatura)
        return (
          <>
            <Alerta texto={alertaTermico('CPU', temperatura, limiares.cpuTemperatura)} />
            <FaixaDados
              dados={[
                { rotulo: 'Uso total', valor: metrica.uso_total === null ? null : `${metrica.uso_total.toFixed(0)}%`, nivel: nivelUso },
                {
                  rotulo: 'Temperatura',
                  valor: temperatura === null ? null : `${temperatura.toFixed(0)} °C`,
                  nivel: nivelTemp,
                },
                {
                  rotulo: 'Frequência',
                  valor: metrica.frequencia_mhz > 0 ? `${metrica.frequencia_mhz} MHz` : null,
                },
                {
                  rotulo: 'Núcleos',
                  valor: `${metrica.num_nucleos_fisicos || '—'} físicos / ${metrica.num_nucleos_logicos} lógicos`,
                },
                { rotulo: 'Boost', valor: null },
                { rotulo: 'Tensão', valor: null },
                { rotulo: 'Consumo', valor: null },
                { rotulo: 'C-states', valor: null },
              ]}
            />
            <GraficoHistorico
              titulo="Uso total"
              tipo="cpu_uso"
              unidade="%"
              maximo={100}
              cor={COR_NIVEL[nivelUso ?? 'ok']}
              indisponivel={metrica.uso_total === null ? textoSemUsoCpu(metrica.uso_motivo) : undefined}
            />
            {metrica.uso_total === null && <DetalheTecnico texto={metrica.uso_detalhe_tecnico} />}
            {metrica.uso_fonte === 'wmi' && metrica.uso_total !== null && (
              <Nota>O uso da CPU vem da leitura alternativa do Windows (WMI): a leitura padrão não respondeu neste computador.</Nota>
            )}
            <GraficoHistorico
              titulo="Temperatura"
              tipo="cpu_temp"
              unidade="°C"
              maximo={110}
              cor={COR_NIVEL[nivelTemp ?? 'ok']}
              indisponivel={temperatura === null ? textoSemTemperatura('CPU', metrica.temperatura_motivo) : undefined}
            />
            <Secao titulo="Uso por núcleo">
              {metrica.uso_por_nucleo.length === 0 ? (
                <Nota>{metrica.uso_total === null ? textoSemUsoCpu(metrica.uso_motivo) : 'Indisponível: o sistema não informa o uso por núcleo.'}</Nota>
              ) : (
                <ul className={styles.nucleos}>
                  {metrica.uso_por_nucleo.map((uso, indice) => {
                    const nivel = nivelDe(uso, limiares.cpuUso)
                    return (
                      <li key={indice} className={styles.nucleo}>
                        <span className={styles.nome}>Núcleo {indice}</span>
                        <span className={styles.uso}>{uso.toFixed(0)}%</span>
                        {nivel && (
                          // Estado em texto, não só na cor da barra (RN13)
                          <span className={styles.nivel} style={{ color: COR_NIVEL[nivel] }}>
                            {ROTULO_NIVEL[nivel]}
                          </span>
                        )}
                        <span
                          className={styles.barra}
                          style={{ width: `${Math.min(100, uso)}%`, background: COR_NIVEL[nivel ?? 'ok'] }}
                        />
                      </li>
                    )
                  })}
                </ul>
              )}
            </Secao>
          </>
        )
      }}
    </TelaDetalhe>
  )
}
