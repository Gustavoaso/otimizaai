import { useEffect, useState } from 'react'
import {
  Activity,
  CircleCheck as IconeOk,
  CircleMinus as IconeSem,
  Cpu,
  HardDrive,
  MemoryStick,
  Monitor,
  OctagonAlert as IconeCritico,
  Thermometer,
  TriangleAlert as IconeAtencao,
  Wifi,
} from 'lucide-react'
import { ChipEstado, type NivelChip } from '../../components/Instrumento/ChipEstado'
import { Segmentos } from '../../components/Instrumento/Segmentos'
import { nivelDe, topoDaEscala, type Nivel } from '../../components/Detalhe/regras-detalhe'
import { useMetricas } from '../../hooks/metricas'
import { useLimiares } from '../../hooks/limiares'
import { paraMbps } from '../../hooks/useMetricaRede'
import { useHealthScore } from '../../hooks/useHealthScore'
import { CARREGANDO, INDISPONIVEL, leituraAtual, textoSemLeitura } from '../../hooks/leitura'
import { GraficoVisaoGeral, type AbaGrafico } from './GraficoVisaoGeral'
import { ListaComponentes, type LinhaComponente } from './ListaComponentes'
import {
  INTERVALO_COLETA_S,
  JANELAS,
  JANELA_5_MIN,
  JANELA_INICIAL,
  gigabytes,
  gigahertz,
  nivelDaNota,
  numero,
  textoAtualizado,
  threadsAtivas,
  type NivelNota,
} from './regras-visao-geral'
import styles from './Dashboard.module.css'

const ABA_CPU: AbaGrafico = { id: 'cpu', rotulo: 'CPU', Icone: Cpu, tipo: 'cpu_uso', unidade: '%' }

const ABAS: AbaGrafico[] = [
  ABA_CPU,
  { id: 'ram', rotulo: 'RAM', Icone: MemoryStick, tipo: 'ram_uso', unidade: '%' },
  { id: 'disco', rotulo: 'Disco', Icone: HardDrive, tipo: 'disco_uso', unidade: '%' },
  { id: 'rede', rotulo: 'Rede', Icone: Wifi, tipo: 'rede_down_mbps', unidade: 'Mbps' },
]

// RN14: causa e ação. Enquanto falta a primeira leitura, é só espera
function descreverSemScore(coletaFalhou: boolean, semDiscos: boolean, calculoFalhou: boolean) {
  if (coletaFalhou) return 'Health Score indisponível: a coleta de métricas não respondeu. Ela tenta de novo sozinha; se não voltar em cerca de um minuto, feche e abra o app.'
  if (semDiscos) return 'Health Score indisponível: a coleta não encontrou nenhum disco. Se ele não aparecer em cerca de um minuto, feche e abra o app.'
  if (calculoFalhou) return 'Health Score indisponível: o cálculo não respondeu. Ele é tentado de novo a cada leitura; se continuar, feche e abra o app.'
  return null
}

const TEXTO_NOTA: Record<NivelNota, string> = { ok: 'Bom', warn: 'Atenção', crit: 'Crítico' }
const TEXTO_NIVEL: Record<Nivel, string> = { ok: 'Normal', warn: 'Atenção', crit: 'Crítico' }

const celsius = (valor: number | null | undefined) => (valor == null ? null : valor.toFixed(0))

// Nota de um componente no resumo do Health Score: número, símbolo e cor só em atenção e crítico (RN13)
function NotaComponente({ rotulo, nota }: { rotulo: string; nota: number | null }) {
  const nivel: NivelChip = nota === null ? 'neutro' : nivelDaNota(nota)
  const classe = nivel === 'warn' ? styles.subW : nivel === 'crit' ? styles.subC : ''
  const texto = nota === null ? 'sem leitura' : TEXTO_NOTA[nivelDaNota(nota)].toLowerCase()
  const Icone = { ok: IconeOk, warn: IconeAtencao, crit: IconeCritico, neutro: IconeSem }[nivel]
  return (
    <div>
      {rotulo}
      <b className={classe}>
        {nota === null ? 'n/d' : nota}
        <Icone size={13} strokeWidth={1.9} role="img" aria-label={texto} />
      </b>
    </div>
  )
}
export function Dashboard() {
  const { cpu, gpu, ram, disco, rede } = useMetricas()
  const { limiares } = useLimiares()
  const [abaId, setAbaId] = useState('cpu')
  const [janelaIdx, setJanelaIdx] = useState(JANELA_INICIAL)
  const [agora, setAgora] = useState(() => new Date())
  useEffect(() => {
    const timer = setInterval(() => setAgora(new Date()), 1000)
    return () => clearInterval(timer)
  }, [])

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

  // Cabeçalho: horário da leitura mais recente que de fato respondeu, de qualquer métrica
  const horarios = [cpu, gpu, ram, disco, rede].flatMap(({ lidoEm }) => (lidoEm ? [lidoEm.getTime()] : []))
  const ultimaLeitura = horarios.length > 0 ? new Date(Math.max(...horarios)) : null

  // CPU: vale o pior entre uso e temperatura, como na RN04
  const niveisCpu = metricaCpu
    ? [nivelDe(metricaCpu.uso_total, limiares.cpuUso), nivelDe(metricaCpu.temperatura_c, limiares.cpuTemperatura)]
    : []
  // Sem uso e sem temperatura não há estado a mostrar: nunca "Normal" por falta de dado (RN13)
  const nivelCpu: Nivel | null = !metricaCpu
    ? null
    : (['crit', 'warn'] as const).find((nivel) => niveisCpu.includes(nivel)) ?? (niveisCpu.some((nivel) => nivel !== null) ? 'ok' : null)

  // GPU não tem limiar de uso: o estado vem da temperatura, se houver; só com uso é "Normal"
  const nivelGpu: Nivel | null = nivelDe(metricaGpu?.temperatura_c, limiares.gpuTemperatura) ?? (metricaGpu?.uso_pct != null ? 'ok' : null)
  const nivelRam: Nivel | null = nivelDe(metricaRam?.uso_pct, limiares.ramUso)
  // O estado do disco vem do limite em vigor (RN18), não do `saude` fixo que o Rust calcula
  const nivelDisco: Nivel | null = !discoPrincipal || discoPrincipal.saude === 'Desconhecido' ? null : nivelDe(discoPrincipal.uso_pct, limiares.discoUso)

  // Linha Temperatura: número, estado e curva são do componente em pior estado (CPU e GPU têm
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
  const motivoTemperatura = metricaCpu?.temperatura_motivo ?? metricaGpu?.temperatura_motivo ?? null

  // Rede não tem teto fixo (Mbps): a escala acompanha o maior valor da janela
  const redeSerie = redePrincipal ? rede.historicoDown : []
  const topoRede = topoDaEscala(Math.max(...redeSerie.map((v) => v ?? 0)))
  const downMbps = redePrincipal ? paraMbps(redePrincipal.down_bps) : null
  const upMbps = redePrincipal ? paraMbps(redePrincipal.up_bps) : null

  const alerta = (nivel: Nivel | null) => (nivel === 'warn' || nivel === 'crit' ? nivel : false)
  const chip = (nivel: Nivel | null, sem: string): { nivel: NivelChip; estado: string } =>
    nivel ? { nivel, estado: TEXTO_NIVEL[nivel] } : { nivel: 'neutro', estado: sem === CARREGANDO ? CARREGANDO : INDISPONIVEL }

  const nomeDisco = discoPrincipal ? `Disco ${discoPrincipal.ponto_montagem.replace(/[\\/]+$/, '') || discoPrincipal.ponto_montagem}` : 'Disco'
  const redeOciosa = downMbps !== null && upMbps !== null && downMbps + upMbps < 0.1

  const linhas: LinhaComponente[] = [
    {
      id: 'cpu',
      nome: 'CPU',
      Icone: Cpu,
      ...chip(nivelCpu, semCpu),
      detalhe: !metricaCpu
        ? semCpu
        : `${metricaCpu.frequencia_mhz > 0 ? `${gigahertz(metricaCpu.frequencia_mhz)} · ` : ''}${metricaCpu.num_nucleos_logicos} threads`,
      pct: metricaCpu?.uso_total ?? null,
      serie: metricaCpu ? cpu.historico : [],
      maximoSerie: 100,
      alerta: alerta(nivelCpu),
      valor: metricaCpu && metricaCpu.uso_total !== null ? { texto: metricaCpu.uso_total.toFixed(0), unidade: '%' } : null,
      semLeitura: metricaCpu ? INDISPONIVEL : semCpu,
    },
    {
      id: 'ram',
      nome: 'RAM',
      Icone: MemoryStick,
      ...chip(nivelRam, semRam),
      detalhe: metricaRam ? `${gigabytes(metricaRam.usada_mb)} / ${gigabytes(metricaRam.total_mb)} GB` : semRam,
      pct: metricaRam?.uso_pct ?? null,
      serie: metricaRam ? ram.historico : [],
      maximoSerie: 100,
      alerta: alerta(nivelRam),
      valor: metricaRam ? { texto: metricaRam.uso_pct.toFixed(0), unidade: '%' } : null,
      semLeitura: semRam,
    },
    {
      id: 'disco',
      nome: nomeDisco,
      Icone: HardDrive,
      ...chip(nivelDisco, semDisco),
      // Como no mockup R2: a vazão de leitura; sem ela (RN14g) volta à capacidade, nunca "0 MB/s"
      detalhe: discoPrincipal
        ? discoPrincipal.leitura_mb_s !== null
          ? `${Math.round(discoPrincipal.leitura_mb_s)} MB/s ler`
          : `${discoPrincipal.tipo} · ${discoPrincipal.usado_gb.toFixed(0)} / ${discoPrincipal.total_gb.toFixed(0)} GB`
        : semDisco,
      pct: discoPrincipal?.uso_pct ?? null,
      serie: discoPrincipal ? disco.historico : [],
      maximoSerie: 100,
      alerta: alerta(nivelDisco),
      valor: discoPrincipal ? { texto: discoPrincipal.uso_pct.toFixed(0), unidade: '%' } : null,
      semLeitura: semDisco,
    },
    {
      id: 'rede',
      nome: 'Rede',
      Icone: Wifi,
      ...(redePrincipal
        ? redeOciosa
          ? { nivel: 'neutro' as const, estado: 'Ocioso' }
          : { nivel: 'ok' as const, estado: 'Normal' }
        : chip(null, semRede)),
      detalhe: redePrincipal && upMbps !== null ? `${redePrincipal.interface} · ↑ ${numero(upMbps, 1)} Mbps` : semRede,
      pct: downMbps !== null ? Math.min(100, (downMbps / topoRede) * 100) : null,
      semFaixas: true,
      serie: redeSerie,
      maximoSerie: topoRede,
      alerta: false,
      valor: downMbps !== null ? { texto: numero(downMbps, 1), unidade: 'Mbps' } : null,
      semLeitura: semRede,
    },
    {
      id: 'gpu',
      nome: 'GPU',
      Icone: Monitor,
      ...chip(nivelGpu, semGpu),
      detalhe: metricaGpu?.uso_pct != null
        ? [metricaGpu.nome, celsius(metricaGpu.temperatura_c) && `${celsius(metricaGpu.temperatura_c)} °C`].filter(Boolean).join(' · ') || 'Sem detalhe'
        : metricaGpu?.uso_motivo ?? semGpu,
      pct: metricaGpu?.uso_pct ?? null,
      serie: metricaGpu ? gpu.historico : [],
      maximoSerie: 100,
      alerta: alerta(nivelGpu),
      valor: metricaGpu?.uso_pct != null ? { texto: metricaGpu.uso_pct.toFixed(0), unidade: '%' } : null,
      semLeitura: 'Sem leitura',
    },
    {
      id: 'temperatura',
      nome: 'Temperatura',
      Icone: Thermometer,
      ...chip(maisQuente?.nivel ?? null, semTemperatura),
      detalhe: maisQuente
        ? [celsius(metricaCpu?.temperatura_c) && `CPU ${celsius(metricaCpu?.temperatura_c)} °C`, celsius(metricaGpu?.temperatura_c) && `GPU ${celsius(metricaGpu?.temperatura_c)} °C`].filter(Boolean).join(' · ')
        : motivoTemperatura ?? semTemperatura,
      pct: maisQuente?.temperatura ?? null,
      serie: maisQuente?.historico ?? [],
      maximoSerie: 110,
      alerta: alerta(maisQuente?.nivel ?? null),
      valor: maisQuente ? { texto: maisQuente.temperatura.toFixed(0), unidade: '°C' } : null,
      semLeitura: 'Sem leitura',
    },
  ]

  // Cabeçalho do gráfico: leitura de agora da aba escolhida
  const aba = ABAS.find((a) => a.id === abaId) ?? ABA_CPU
  const cabecalhos = {
    cpu: {
      valor: metricaCpu && metricaCpu.uso_total !== null ? { texto: metricaCpu.uso_total.toFixed(0), unidade: '%' } : null,
      semLeitura: metricaCpu ? INDISPONIVEL : semCpu,
      // PREMISSA: thread ativa = núcleo lógico com pelo menos 1% de uso na leitura atual
      detalhe: metricaCpu
        ? `${metricaCpu.frequencia_mhz > 0 ? `${gigahertz(metricaCpu.frequencia_mhz)} · ` : ''}${threadsAtivas(metricaCpu.uso_por_nucleo)} threads ativas`
        : null,
    },
    ram: {
      valor: metricaRam ? { texto: metricaRam.uso_pct.toFixed(0), unidade: '%' } : null,
      semLeitura: semRam,
      detalhe: metricaRam ? `${gigabytes(metricaRam.usada_mb)} / ${gigabytes(metricaRam.total_mb)} GB` : null,
    },
    disco: {
      valor: discoPrincipal ? { texto: discoPrincipal.uso_pct.toFixed(0), unidade: '%' } : null,
      semLeitura: semDisco,
      detalhe: discoPrincipal ? `${nomeDisco} · ${discoPrincipal.usado_gb.toFixed(0)} / ${discoPrincipal.total_gb.toFixed(0)} GB` : null,
    },
    rede: {
      valor: downMbps !== null ? { texto: numero(downMbps, 1), unidade: 'Mbps' } : null,
      semLeitura: semRede,
      detalhe: redePrincipal && upMbps !== null ? `${redePrincipal.interface} · ↑ ${numero(upMbps, 1)} Mbps` : null,
    },
  }
  const janela = JANELAS[janelaIdx] ?? JANELA_5_MIN

  const notaCpu = health && (metricaCpu?.uso_total != null || metricaCpu?.temperatura_c != null) ? health.cpu_score : null
  const notaGpu = health && metricaGpu?.uso_pct != null ? health.gpu_score : null

  return (
    <div className={styles.dashboard}>
      <header className={styles.hd}>
        <h1>Visão Geral</h1>
        <span className={styles.sub}>{textoAtualizado(ultimaLeitura, agora)}</span>
        <div className={styles.spl}>
          <span className={styles.live}>
            <i aria-hidden="true" />
            {coletaFalhou ? 'Coleta sem resposta' : `Coleta a cada ${INTERVALO_COLETA_S} s`}
          </span>
          <div className={styles.seg} role="group" aria-label="Janela do gráfico">
            {JANELAS.map((j, i) => (
              <button key={j.id} type="button" aria-pressed={i === janelaIdx} className={i === janelaIdx ? styles.segOn : ''} onClick={() => setJanelaIdx(i)}>
                {j.rotulo}
              </button>
            ))}
          </div>
        </div>
      </header>

      <section className={`${styles.card} ${styles.hl}`} aria-label="Health Score">
        <div>
          <div className={styles.lb}>
            <Activity size={15} strokeWidth={1.9} aria-hidden="true" />
            Health Score
          </div>
          <div className={styles.hs}>
            {health ? health.score : '—'}
            <small>/100</small>
          </div>
          <ChipEstado
            className={styles.tagSaude ?? ''}
            nivel={health ? nivelDaNota(health.score) : 'neutro'}
            texto={health ? TEXTO_NOTA[nivelDaNota(health.score)] : semScore}
          />
        </div>
        <div>
          <Segmentos pct={health ? health.score : 0} total={50} tamanho="grande" semFaixas rotulo={health ? `Health Score: ${health.score} de 100` : `Health Score: ${semScore.toLowerCase()}`} />
          <div className={styles.subs}>
            <NotaComponente rotulo="CPU" nota={notaCpu} />
            <NotaComponente rotulo="RAM" nota={health ? health.ram_score : null} />
            <NotaComponente rotulo="Disco" nota={health ? health.disco_score : null} />
            <NotaComponente rotulo="GPU" nota={notaGpu} />
            {/* A rede não entra no cálculo (RN04) */}
            <NotaComponente rotulo="Rede" nota={null} />
          </div>
          {motivoSemScore && (
            <p className={styles.motivo} role="status">
              {motivoSemScore}
            </p>
          )}
        </div>
      </section>

      <div className={styles.mr}>
        <GraficoVisaoGeral abas={ABAS} abaAtiva={aba} aoEscolherAba={setAbaId} janela={janela} cabecalho={cabecalhos[aba.id as keyof typeof cabecalhos]} />
        <ListaComponentes linhas={linhas} />
      </div>
    </div>
  )
}
