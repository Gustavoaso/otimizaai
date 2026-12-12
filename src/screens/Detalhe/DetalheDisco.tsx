import { COR_NIVEL, FaixaDados, Nota, Secao, Tabela, TelaDetalhe } from '../../components/Detalhe/Detalhe'
import { GraficoHistorico } from '../../components/GraficoHistorico/GraficoHistorico'
import { useMetricas } from '../../hooks/metricas'
import { useLimiares } from '../../hooks/limiares'
import { nivelDe } from '../../components/Detalhe/regras-detalhe'

const ROTULO_OCUPACAO = { ok: 'Normal', warn: 'Atenção', crit: 'Crítico' }

export function DetalheDisco() {
  const { discos, principal, carregado, erro } = useMetricas().disco
  const { limiares } = useLimiares()

  return (
    <TelaDetalhe carregado={carregado} erro={erro}>
      {() => {
        const nivel = nivelDe(principal?.uso_pct, limiares.discoUso)
        return (
          <>
            {!principal && <Nota>Nenhum disco encontrado pelo sistema.</Nota>}
            <FaixaDados
              dados={[
                {
                  rotulo: 'Ocupação',
                  valor: principal ? `${principal.uso_pct.toFixed(0)}%` : null,
                  nivel,
                },
                { rotulo: 'IOPS', valor: null },
                { rotulo: 'Latência', valor: null },
                { rotulo: 'Throughput', valor: null },
                { rotulo: 'S.M.A.R.T.', valor: null },
                { rotulo: 'Temperatura', valor: null },
              ]}
            />
            <GraficoHistorico
              titulo="Ocupação do maior volume"
              tipo="disco_uso"
              unidade="%"
              maximo={100}
              cor={COR_NIVEL[nivel ?? 'ok']}
            />
            <Secao titulo="Volumes">
              <Tabela
                colunas={['Nome', 'Montagem', 'Tipo', 'Usado', 'Total', 'Ocupação']}
                linhas={discos.map((d) => {
                  const nivelVolume = nivelDe(d.uso_pct, limiares.discoUso)
                  return [
                    d.nome || '—',
                    d.ponto_montagem,
                    d.tipo,
                    `${d.usado_gb.toFixed(0)} GB`,
                    `${d.total_gb.toFixed(0)} GB`,
                    `${d.uso_pct.toFixed(0)}%${nivelVolume ? ` · ${ROTULO_OCUPACAO[nivelVolume]}` : ''}`,
                  ]
                })}
              />
              <Nota>O estado reflete só o espaço ocupado, não a saúde física do disco.</Nota>
            </Secao>
          </>
        )
      }}
    </TelaDetalhe>
  )
}
