import { FaixaDados, Nota, Secao, Tabela, TelaDetalhe } from '../../components/Detalhe/Detalhe'
import { GraficoHistorico } from '../../components/GraficoHistorico/GraficoHistorico'
import { useMetricas } from '../../hooks/metricas'
import { paraMbps } from '../../hooks/useMetricaRede'
import { formatarTotal } from '../../components/Detalhe/regras-detalhe'
import { formatarMs, formatarPerda } from '../../hooks/redeAtiva'
import { useDownload } from '../../hooks/useDownload'
import { usePing } from '../../hooks/usePing'
import { TestePing } from './TestePing'
import styles from './DetalheRede.module.css'

const emMbps = (bytesPorSegundo: number) => `${paraMbps(bytesPorSegundo).toFixed(2)} Mbps`

export function DetalheRede() {
  const { interfaces, principal, carregado, erro } = useMetricas().rede
  const ping = usePing()
  const velocidade = useDownload()
  const resumo = ping.fase.tipo === 'resultado' ? ping.fase.resumo : null

  return (
    <TelaDetalhe carregado={carregado} erro={erro}>
      {() => (
        <>
          {!principal && <Nota>Nenhuma interface de rede encontrada pelo sistema.</Nota>}
          <FaixaDados
            dados={[
              { rotulo: 'Interface mais ativa', valor: principal?.interface ?? null },
              { rotulo: '↓ Download', valor: principal ? emMbps(principal.down_bps) : null },
              { rotulo: '↑ Upload', valor: principal ? emMbps(principal.up_bps) : null },
              { rotulo: 'Ping', valor: resumo?.mediana_ms != null ? formatarMs(resumo.mediana_ms) : null },
              { rotulo: 'Jitter', valor: resumo?.jitter_ms != null ? formatarMs(resumo.jitter_ms) : null },
              { rotulo: 'Perda de pacotes', valor: resumo ? formatarPerda(resumo.perda_pct) : null },
              { rotulo: 'Wi-Fi', valor: null },
            ]}
          />
          <TestePing ping={ping} velocidade={velocidade} />
          <div className={styles.graficos}>
            <GraficoHistorico titulo="↓ Download" tipo="rede_down_mbps" unidade="Mbps" cor="var(--info)" />
            <GraficoHistorico titulo="↑ Upload" tipo="rede_up_mbps" unidade="Mbps" cor="var(--ok)" />
          </div>
          <Secao titulo="Interfaces">
            <Tabela
              colunas={['Interface', '↓ Agora', '↑ Agora', 'Recebido', 'Enviado']}
              linhas={interfaces.map((i) => [
                i.interface,
                emMbps(i.down_bps),
                emMbps(i.up_bps),
                formatarTotal(i.down_mb_total),
                formatarTotal(i.up_mb_total),
              ])}
            />
          </Secao>
          <Secao titulo="Uso por processo">
            <Nota>Indisponível: o app ainda não mede a rede por processo.</Nota>
          </Secao>
        </>
      )}
    </TelaDetalhe>
  )
}
