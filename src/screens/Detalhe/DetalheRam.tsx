import { COR_NIVEL, FaixaDados, Secao, TelaDetalhe } from '../../components/Detalhe/Detalhe'
import { GraficoHistorico } from '../../components/GraficoHistorico/GraficoHistorico'
import { useMetricas } from '../../hooks/metricas'
import { useLimiares } from '../../hooks/limiares'
import { nivelDe } from '../../components/Detalhe/regras-detalhe'

const emGb = (megabytes: number) => `${(megabytes / 1024).toFixed(1)} GB`

export function DetalheRam() {
  const { metrica, erro } = useMetricas().ram
  const { limiares } = useLimiares()

  return (
    <TelaDetalhe carregado={metrica !== null} erro={erro}>
      {() => {
        if (!metrica) return null
        const nivel = nivelDe(metrica.uso_pct, limiares.ramUso)
        const temSwap = metrica.swap_total_mb > 0
        return (
          <>
            <FaixaDados
              dados={[
                { rotulo: 'Uso', valor: `${metrica.uso_pct.toFixed(0)}%`, nivel },
                { rotulo: 'Usada', valor: emGb(metrica.usada_mb) },
                { rotulo: 'Total', valor: emGb(metrica.total_mb) },
                { rotulo: 'Cache', valor: null },
                { rotulo: 'Pressão', valor: null },
                { rotulo: 'Frequência / timings', valor: null },
              ]}
            />
            <GraficoHistorico
              titulo="Uso de memória"
              tipo="ram_uso"
              unidade="%"
              maximo={100}
              cor={COR_NIVEL[nivel ?? 'ok']}
            />
            <Secao titulo="Memória e swap">
              <FaixaDados
                dados={[
                  { rotulo: 'Swap usada', valor: emGb(metrica.swap_usada_mb) },
                  { rotulo: 'Swap total', valor: emGb(metrica.swap_total_mb) },
                  { rotulo: 'Uso do swap', valor: temSwap ? `${metrica.swap_uso_pct.toFixed(0)}%` : 'Sem swap' },
                ]}
              />
            </Secao>
          </>
        )
      }}
    </TelaDetalhe>
  )
}
