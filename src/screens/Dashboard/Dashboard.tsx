import { Cpu, Monitor, MemoryStick, HardDrive, Network, Thermometer } from 'lucide-react'
import { MetricCard } from '../../components/MetricCard/MetricCard'
import { topoDaEscala } from '../../components/Detalhe/regras-detalhe'
import { useMetricas } from '../../hooks/metricas'
import { paraMbps } from '../../hooks/useMetricaRede'
import { useHealthScore } from '../../hooks/useHealthScore'
import styles from './Dashboard.module.css'

// Gera pontos aleatórios num intervalo — PREMISSA: dados estáticos para métricas ainda sem coleta Rust
function gerarPontos(qtd: number, min: number, max: number): number[] {
  return Array.from({ length: qtd }, () => Math.floor(Math.random() * (max - min + 1)) + min)
}
const DADOS_CPU_PLACEHOLDER = gerarPontos(60, 60, 80)
const DADOS_GPU = gerarPontos(60, 45, 70)
const DADOS_RAM = gerarPontos(60, 70, 85)
const DADOS_DISCO = gerarPontos(60, 30, 50)
const DADOS_REDE_PLACEHOLDER = gerarPontos(60, 20, 60)
const DADOS_TEMP = gerarPontos(60, 65, 78)

const COR_STATUS: Record<string, string> = {
  Ok: 'var(--accent)',
  Warn: '#F4A432',
  Crit: '#F44336',
}

function HealthScoreRing({ pontuacao, status }: { pontuacao: number; status: string }) {
  const raio = 46
  const circunferencia = 2 * Math.PI * raio
  const progresso = (pontuacao / 100) * circunferencia
  const offset = circunferencia - progresso
  const cor = COR_STATUS[status] ?? 'var(--accent)'

  return (
    <div className={styles.healthScoreContainer}>
      <svg
        width={120}
        height={120}
        viewBox="0 0 120 120"
        aria-label={`Health Score: ${pontuacao} de 100 — Status: ${status}`}
        role="img"
      >
        {/* Trilha de fundo */}
        <circle
          cx={60}
          cy={60}
          r={raio}
          fill="none"
          stroke="var(--track)"
          strokeWidth={6}
        />
        {/* Arco de progresso */}
        <circle
          cx={60}
          cy={60}
          r={raio}
          fill="none"
          stroke={cor}
          strokeWidth={6}
          strokeLinecap="round"
          strokeDasharray={circunferencia}
          strokeDashoffset={offset}
          transform="rotate(-90 60 60)"
        />
        {/* Número central */}
        <text
          x={60}
          y={56}
          textAnchor="middle"
          dominantBaseline="auto"
          fill={cor}
          fontFamily="var(--font-display)"
          fontSize={28}
        >
          {pontuacao}
        </text>
        {/* Label abaixo */}
        <text
          x={60}
          y={76}
          textAnchor="middle"
          dominantBaseline="auto"
          fill="var(--text-secondary)"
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

export function Dashboard() {
  const { cpu, gpu, ram, disco, rede } = useMetricas()
  const { metrica: metricaCpu, historico: historicoCpu } = cpu
  const { metrica: metricaGpu, historico: historicoGpu } = gpu
  const { metrica: metricaRam, historico: historicoRam } = ram
  const { principal: discoPrincipal, historico: historicoDisco } = disco
  const { principal: redePrincipal, historicoDown: historicoRedeDown } = rede

  const health = useHealthScore({ cpu: metricaCpu, gpu: metricaGpu, ram: metricaRam, disco: discoPrincipal })
  const healthScore = health?.score ?? 85
  const healthStatus = health?.status ?? 'Ok'

  // Derivações de exibição a partir da métrica real (ou placeholder se Rust não disponível)
  const cpuValue = metricaCpu ? `${metricaCpu.uso_total.toFixed(0)}%` : '—'
  const cpuFreq = metricaCpu ? `${metricaCpu.frequencia_mhz} MHz` : '—'
  const cpuTemp = metricaCpu
    ? `${metricaCpu.temperatura_c?.toFixed(0) ?? '—'} °C`
    : '—'
  const cpuChartData = historicoCpu.length > 0 ? historicoCpu : DADOS_CPU_PLACEHOLDER

  // Derivações de exibição a partir da métrica RAM real (ou placeholder se Rust não disponível)
  const ramValue = metricaRam ? `${(metricaRam.usada_mb / 1024).toFixed(1)} GB` : '—'
  const ramStatus = metricaRam
    ? metricaRam.uso_pct > 90
      ? 'crit' as const
      : metricaRam.uso_pct > 75
        ? 'warn' as const
        : 'ok' as const
    : 'ok' as const
  const ramChartData = historicoRam.length > 0 ? historicoRam : DADOS_RAM

  // Derivações de exibição a partir da métrica GPU real (ou placeholder se Rust não disponível)
  const gpuValue = metricaGpu?.uso_pct != null ? `${metricaGpu.uso_pct.toFixed(0)}%` : '—'
  const gpuTemp = metricaGpu?.temperatura_c != null ? `${metricaGpu.temperatura_c.toFixed(0)} °C` : '—'
  const gpuNome = metricaGpu?.nome ?? null
  const gpuChartData = historicoGpu.length > 0 ? historicoGpu : DADOS_GPU

  // Derivações de exibição a partir da métrica Disco real (ou placeholder se Rust não disponível)
  const discoValue = discoPrincipal ? `${discoPrincipal.usado_gb.toFixed(0)} GB` : '—'
  const discoStatus = discoPrincipal
    ? discoPrincipal.saude === 'Crit'
      ? 'crit' as const
      : discoPrincipal.saude === 'Warn'
        ? 'warn' as const
        : 'ok' as const
    : 'ok' as const
  const discoChartData = historicoDisco.length > 0 ? historicoDisco : DADOS_DISCO

  // Rede não tem teto fixo (Mbps): a escala acompanha o maior valor da janela
  const redeChartData = historicoRedeDown.length > 0 ? historicoRedeDown : DADOS_REDE_PLACEHOLDER

  return (
    <div className={styles.dashboard}>
      {/* Health Score + título */}
      <div className={styles.topoSaude}>
        <HealthScoreRing pontuacao={healthScore} status={healthStatus} />
        <div className={styles.infoSaude}>
          <span className={styles.saudeLabel}>{ROTULO_STATUS[healthStatus] ?? 'Sistema saudável'}</span>
          <span className={styles.saudeDesc}>Score calculado em tempo real</span>
        </div>
      </div>

      {/* Grid de cards */}
      <div className={styles.grid}>
        <MetricCard
          label="CPU"
          value={cpuValue}
          status="ok"
          icon={<Cpu size={16} strokeWidth={1.5} />}
          chartData={cpuChartData}
          subValues={[
            { label: 'Freq.', value: cpuFreq },
            { label: 'Temp.', value: cpuTemp },
          ]}
        />
        <MetricCard
          label="GPU"
          value={gpuValue}
          status="ok"
          icon={<Monitor size={16} strokeWidth={1.5} />}
          chartData={gpuChartData}
          subValues={[
            ...(gpuNome ? [{ label: 'Modelo', value: gpuNome }] : []),
            { label: 'Temp.', value: gpuTemp },
          ]}
        />
        <MetricCard
          label="RAM"
          value={ramValue}
          status={ramStatus}
          icon={<MemoryStick size={16} strokeWidth={1.5} />}
          chartData={ramChartData}
          subValues={[
            { label: 'Uso', value: metricaRam ? `${metricaRam.uso_pct.toFixed(0)}%` : '—' },
            { label: 'Swap', value: metricaRam ? `${metricaRam.swap_usada_mb} MB` : '—' },
          ]}
        />
        <MetricCard
          label="Disco"
          value={discoValue}
          status={discoStatus}
          icon={<HardDrive size={16} strokeWidth={1.5} />}
          chartData={discoChartData}
          subValues={[
            { label: 'Total', value: discoPrincipal ? `${discoPrincipal.total_gb.toFixed(0)} GB` : '—' },
            { label: 'Tipo', value: discoPrincipal?.tipo ?? '—' },
            { label: 'Montagem', value: discoPrincipal?.ponto_montagem ?? '—' },
          ]}
        />
        <MetricCard
          label="Rede"
          value={redePrincipal ? `↓ ${paraMbps(redePrincipal.down_bps).toFixed(1)} Mbps` : '—'}
          status="info"
          icon={<Network size={16} strokeWidth={1.5} />}
          chartData={redeChartData}
          maximo={topoDaEscala(Math.max(...redeChartData))}
          subValues={[
            { label: 'Upload', value: redePrincipal ? `↑ ${paraMbps(redePrincipal.up_bps).toFixed(1)} Mbps` : '—' },
            { label: 'Interface', value: redePrincipal?.interface ?? '—' },
          ]}
        />
        <MetricCard
          label="Temperatura"
          value="71 °C"
          status="warn"
          icon={<Thermometer size={16} strokeWidth={1.5} />}
          chartData={DADOS_TEMP}
          subValues={[
            { label: 'CPU', value: '71 °C' },
            { label: 'GPU', value: '65 °C' },
          ]}
        />
      </div>
    </div>
  )
}
