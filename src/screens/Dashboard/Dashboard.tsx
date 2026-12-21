import { Cpu, Monitor, MemoryStick, HardDrive, Network, Thermometer } from 'lucide-react'
import { MetricCard, type StatusMetrica } from '../../components/MetricCard/MetricCard'
import { nivelDe, topoDaEscala, type Nivel } from '../../components/Detalhe/regras-detalhe'
import { useMetricas } from '../../hooks/metricas'
import { useLimiares } from '../../hooks/limiares'
import { paraMbps } from '../../hooks/useMetricaRede'
import { useHealthScore, type ResultadoHealth } from '../../hooks/useHealthScore'
import { CARREGANDO, INDISPONIVEL, leituraAtual, textoSemLeitura } from '../../hooks/leitura'
import styles from './Dashboard.module.css'

// O anel segue o tema (D-074): estado normal em tom neutro, atenção e crítico com cor e texto
const COR_STATUS: Record<string, string> = {
  Ok: 'var(--accent)',
  Warn: 'var(--hero-warn)',
  Crit: 'var(--hero-crit)',
}

// Sem pontuação o anel fica só com a trilha: nem arco, nem número
function HealthScoreRing({ health, semScore }: { health: ResultadoHealth | null; semScore: string }) {
  const raio = 46
  const circunferencia = 2 * Math.PI * raio

  return (
    <div className={styles.healthScoreContainer}>
      <svg
        width={120}
        height={120}
        viewBox="0 0 120 120"
        aria-label={
          health
            ? `Health Score: ${health.score} de 100 — Status: ${health.status}`
            : `Health Score: ${semScore === CARREGANDO ? 'carregando' : 'indisponível'}`
        }
        role="img"
      >
        {/* Trilha de fundo */}
        <circle
          cx={60}
          cy={60}
          r={raio}
          fill="none"
          stroke="var(--hero-track)"
          strokeWidth={6}
        />
        {health && (
          <>
            {/* Arco de progresso */}
            <circle
              cx={60}
              cy={60}
              r={raio}
              fill="none"
              stroke={COR_STATUS[health.status]}
              strokeWidth={6}
              strokeLinecap="round"
              strokeDasharray={circunferencia}
              strokeDashoffset={circunferencia * (1 - health.score / 100)}
              transform="rotate(-90 60 60)"
            />
            {/* Número central */}
            <text
              x={60}
              y={56}
              textAnchor="middle"
              dominantBaseline="auto"
              fill={COR_STATUS[health.status]}
              fontFamily="var(--font-display)"
              fontSize={28}
            >
              {health.score}
            </text>
          </>
        )}
        {/* Label abaixo */}
        <text
          x={60}
          y={76}
          textAnchor="middle"
          dominantBaseline="auto"
          fill="var(--hero-text-secondary)"
          fontFamily="var(--font-body)"
          fontSize={9}
          fontWeight={500}
          letterSpacing="0.1em"
        >
          SAÚDE
        </text>
      </svg>
    </div>
  )
}

const ROTULO_STATUS: Record<string, string> = {
  Ok: 'Sistema saudável',
  Warn: 'Atenção necessária',
  Crit: 'Sistema crítico',
}

// RN14: causa e ação. Enquanto falta a primeira leitura, é só espera
function descreverSemScore(coletaFalhou: boolean, semDiscos: boolean, calculoFalhou: boolean) {
  if (coletaFalhou) return 'Health Score indisponível: a coleta de métricas não respondeu. Ela tenta de novo sozinha; se não voltar em cerca de um minuto, feche e abra o app.'
  if (semDiscos) return 'Health Score indisponível: a coleta não encontrou nenhum disco. Se ele não aparecer em cerca de um minuto, feche e abra o app.'
  if (calculoFalhou) return 'Health Score indisponível: o cálculo não respondeu. Ele é tentado de novo a cada leitura; se continuar, feche e abra o app.'
  return null
}

const celsius = (valor: number | null | undefined, semLeitura: string) =>
  valor == null ? semLeitura : `${valor.toFixed(0)} °C`

export function Dashboard() {
  const { cpu, gpu, ram, disco, rede } = useMetricas()
  const { limiares } = useLimiares()
  // null = sem leitura atual (ainda carregando ou coleta falhando)
  const metricaCpu = leituraAtual(cpu.metrica, cpu.erro)
  const metricaGpu = leituraAtual(gpu.metrica, gpu.erro)
  const metricaRam = leituraAtual(ram.metrica, ram.erro)
  const discoPrincipal = leituraAtual(disco.principal, disco.erro)
  const redePrincipal = leituraAtual(rede.principal, rede.erro)
  const semCpu = textoSemLeitura(cpu.metrica !== null, cpu.erro)
  const semGpu = textoSemLeitura(gpu.metrica !== null, gpu.erro)
  const semRam = textoSemLeitura(ram.metrica !== null, ram.erro)
  const semDisco = textoSemLeitura(disco.carregado, disco.erro)
  const semRede = textoSemLeitura(rede.carregado, rede.erro)

  const { health, erro: erroCalculo } = useHealthScore({
    cpu: metricaCpu,
    gpu: metricaGpu,
    ram: metricaRam,
    disco: discoPrincipal,
  })
  // Sem CPU, RAM ou disco não há cálculo (a GPU é opcional no health.rs)
  const coletaFalhou = cpu.erro || ram.erro || disco.erro
  const semDiscos = disco.carregado && !disco.principal
  const motivoSemScore = descreverSemScore(coletaFalhou, semDiscos, erroCalculo)
  const semScore = motivoSemScore ? INDISPONIVEL : CARREGANDO

  // CPU: vale o pior entre uso e temperatura, como na RN04
  const niveisCpu = metricaCpu
    ? [nivelDe(metricaCpu.uso_total, limiares.cpuUso), nivelDe(metricaCpu.temperatura_c, limiares.cpuTemperatura)]
    : []
  const cpuStatus: StatusMetrica = !metricaCpu
    ? 'sem-leitura'
    : (['crit', 'warn'] as const).find((nivel) => niveisCpu.includes(nivel)) ??
      // Sem uso e sem temperatura não há estado a mostrar: nunca "Normal" por falta de dado (RN13)
      (niveisCpu.some((nivel) => nivel !== null) ? 'ok' : 'sem-leitura')

  // GPU não tem limiar de uso: o estado vem da temperatura, se houver
  const gpuStatus: StatusMetrica =
    nivelDe(metricaGpu?.temperatura_c, limiares.gpuTemperatura) ?? (metricaGpu?.uso_pct != null ? 'info' : 'sem-leitura')

  const ramStatus: StatusMetrica = nivelDe(metricaRam?.uso_pct, limiares.ramUso) ?? 'sem-leitura'

  const discoStatus: StatusMetrica =
    !discoPrincipal || discoPrincipal.saude === 'Desconhecido'
      ? 'sem-leitura'
      : // O estado vem do limite em vigor (RN18), não do `saude` fixo que o Rust calcula
        (nivelDe(discoPrincipal.uso_pct, limiares.discoUso) ?? 'sem-leitura')

  // Card Temperatura: número, estado e curva são do componente em pior estado (CPU e GPU têm
  // limites próprios, RN18) e, no mesmo estado, do mais quente
  const GRAVIDADE: Record<Nivel, number> = { ok: 0, warn: 1, crit: 2 }
  const [maisQuente] = [
    { temperatura: metricaCpu?.temperatura_c, historico: cpu.historicoTemp, limiar: limiares.cpuTemperatura },
    { temperatura: metricaGpu?.temperatura_c, historico: gpu.historicoTemp, limiar: limiares.gpuTemperatura },
  ]
    .flatMap(({ temperatura, historico, limiar }) =>
      temperatura == null ? [] : [{ temperatura, historico, nivel: nivelDe(temperatura, limiar) ?? 'ok' }],
    )
    .sort((a, b) => GRAVIDADE[b.nivel] - GRAVIDADE[a.nivel] || b.temperatura - a.temperatura)
  const semTemperatura = semCpu === CARREGANDO || semGpu === CARREGANDO ? CARREGANDO : INDISPONIVEL

  // Rede não tem teto fixo (Mbps): a escala acompanha o maior valor da janela
  const redeChartData = redePrincipal ? rede.historicoDown : []
  const topoRede = topoDaEscala(Math.max(...redeChartData.map((v) => v ?? 0)))

  return (
    <div className={styles.dashboard}>
      {/* Health Score + título */}
      <div className={styles.topoSaude}>
        <HealthScoreRing health={health} semScore={semScore} />
        <div className={styles.infoSaude}>
          <span className={styles.saudeLabel}>{health ? ROTULO_STATUS[health.status] : semScore}</span>
          <span className={styles.saudeDesc}>
            {health ? 'Score calculado em tempo real' : motivoSemScore ?? 'Aguardando as primeiras leituras.'}
          </span>
        </div>
      </div>

      {/* Grid de cards */}
      <div className={styles.grid}>
        <MetricCard
          label="CPU"
          value={metricaCpu ? (metricaCpu.uso_total === null ? INDISPONIVEL : `${metricaCpu.uso_total.toFixed(0)}%`) : semCpu}
          status={cpuStatus}
          icon={<Cpu size={16} strokeWidth={1.5} />}
          chartData={metricaCpu ? cpu.historico : []}
          subValues={[
            {
              label: 'Freq.',
              value: !metricaCpu ? semCpu : metricaCpu.frequencia_mhz > 0 ? `${metricaCpu.frequencia_mhz} MHz` : INDISPONIVEL,
            },
            { label: 'Temp.', value: celsius(metricaCpu?.temperatura_c, semCpu) },
          ]}
        />
        <MetricCard
          label="GPU"
          value={metricaGpu?.uso_pct != null ? `${metricaGpu.uso_pct.toFixed(0)}%` : semGpu}
          status={gpuStatus}
          icon={<Monitor size={16} strokeWidth={1.5} />}
          chartData={metricaGpu ? gpu.historico : []}
          subValues={[
            ...(metricaGpu?.nome ? [{ label: 'Modelo', value: metricaGpu.nome }] : []),
            { label: 'Temp.', value: celsius(metricaGpu?.temperatura_c, semGpu) },
          ]}
        />
        <MetricCard
          label="RAM"
          value={metricaRam ? `${(metricaRam.usada_mb / 1024).toFixed(1)} GB` : semRam}
          status={ramStatus}
          icon={<MemoryStick size={16} strokeWidth={1.5} />}
          chartData={metricaRam ? ram.historico : []}
          subValues={[
            { label: 'Uso', value: metricaRam ? `${metricaRam.uso_pct.toFixed(0)}%` : semRam },
            { label: 'Swap', value: metricaRam ? `${metricaRam.swap_usada_mb} MB` : semRam },
          ]}
        />
        <MetricCard
          label="Disco"
          value={discoPrincipal ? `${discoPrincipal.usado_gb.toFixed(0)} GB` : semDisco}
          status={discoStatus}
          icon={<HardDrive size={16} strokeWidth={1.5} />}
          chartData={discoPrincipal ? disco.historico : []}
          subValues={[
            { label: 'Total', value: discoPrincipal ? `${discoPrincipal.total_gb.toFixed(0)} GB` : semDisco },
            { label: 'Tipo', value: discoPrincipal?.tipo ?? semDisco },
            { label: 'Montagem', value: discoPrincipal?.ponto_montagem ?? semDisco },
          ]}
        />
        <MetricCard
          label="Rede"
          value={redePrincipal ? `↓ ${paraMbps(redePrincipal.down_bps).toFixed(1)} Mbps` : semRede}
          status={redePrincipal ? 'info' : 'sem-leitura'}
          icon={<Network size={16} strokeWidth={1.5} />}
          chartData={redeChartData}
          maximo={topoRede}
          subValues={[
            // Sem curva desenhada não há escala a informar
            ...(redeChartData.length >= 2 ? [{ label: 'Escala', value: `0–${topoRede} Mbps` }] : []),
            { label: 'Upload', value: redePrincipal ? `↑ ${paraMbps(redePrincipal.up_bps).toFixed(1)} Mbps` : semRede },
            { label: 'Interface', value: redePrincipal?.interface ?? semRede },
          ]}
        />
        <MetricCard
          label="Temperatura"
          value={celsius(maisQuente?.temperatura, semTemperatura)}
          status={maisQuente?.nivel ?? 'sem-leitura'}
          icon={<Thermometer size={16} strokeWidth={1.5} />}
          chartData={maisQuente?.historico ?? []}
          maximo={110}
          subValues={[
            { label: 'CPU', value: celsius(metricaCpu?.temperatura_c, semCpu) },
            { label: 'GPU', value: celsius(metricaGpu?.temperatura_c, semGpu) },
          ]}
        />
      </div>
    </div>
  )
}
