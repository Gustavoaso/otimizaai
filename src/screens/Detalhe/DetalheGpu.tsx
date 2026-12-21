import { Alerta, COR_NIVEL, DetalheTecnico, FaixaDados, Nota, Secao, TelaDetalhe } from '../../components/Detalhe/Detalhe'
import { GraficoHistorico } from '../../components/GraficoHistorico/GraficoHistorico'
import { useMetricas } from '../../hooks/metricas'
import { useLimiares } from '../../hooks/limiares'
import { textoSemTemperatura, textoSemUsoGpu } from '../../hooks/motivos'
import { alertaTermico, nivelDe } from '../../components/Detalhe/regras-detalhe'

export function DetalheGpu() {
  const { metrica, erro } = useMetricas().gpu
  const { limiares } = useLimiares()

  return (
    <TelaDetalhe carregado={metrica !== null} erro={erro}>
      {() => {
        if (!metrica) return null
        const { uso_pct: uso, temperatura_c: temperatura, vram_usada_mb: usada, vram_total_mb: total } = metrica
        const nivelTemp = nivelDe(temperatura, limiares.gpuTemperatura)
        return (
          <>
            <Alerta texto={alertaTermico('GPU', temperatura, limiares.gpuTemperatura)} />
            <FaixaDados
              dados={[
                { rotulo: 'Modelo', valor: metrica.nome },
                { rotulo: 'Uso', valor: uso === null ? null : `${uso.toFixed(0)}%` },
                {
                  rotulo: 'Temperatura',
                  valor: temperatura === null ? null : `${temperatura.toFixed(0)} °C`,
                  nivel: nivelTemp,
                },
                { rotulo: 'Clocks', valor: null },
                { rotulo: 'Consumo', valor: null },
                { rotulo: 'Ventoinha', valor: null },
                { rotulo: 'Throttling', valor: null },
              ]}
            />
            <GraficoHistorico
              titulo="Uso"
              tipo="gpu_uso"
              unidade="%"
              maximo={100}
              cor="var(--info)"
              indisponivel={uso === null ? textoSemUsoGpu(metrica.uso_motivo) : undefined}
            />
            {uso === null && <DetalheTecnico texto={metrica.uso_detalhe_tecnico} />}
            <GraficoHistorico
              titulo="Temperatura"
              tipo="gpu_temp"
              unidade="°C"
              maximo={110}
              cor={COR_NIVEL[nivelTemp ?? 'ok']}
              indisponivel={temperatura === null ? textoSemTemperatura('GPU', metrica.temperatura_motivo) : undefined}
            />
            <Secao titulo="Memória de vídeo">
              <FaixaDados
                dados={[
                  { rotulo: 'VRAM usada', valor: usada === null ? null : `${usada} MB` },
                  { rotulo: 'VRAM total', valor: total === null ? null : `${total} MB` },
                ]}
              />
              <Nota>Dados de GPU variam por sistema e driver; leitura completa prevista para a Fase 4.</Nota>
            </Secao>
          </>
        )
      }}
    </TelaDetalhe>
  )
}
