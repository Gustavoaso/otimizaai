import {
  LayoutDashboard,
  Cpu,
  Monitor,
  MemoryStick,
  HardDrive,
  Network,
  FolderSearch,
  Eraser,
  SlidersHorizontal,
  Zap,
  Settings,
  Gamepad2,
  Gauge,
  Stethoscope,
  Download,
} from 'lucide-react'
import { useMetricas } from '../../hooks/metricas'
import { useAtualizacao } from '../../hooks/atualizacao'
import { usePlataforma } from '../../hooks/usePlataforma'
import { INDISPONIVEL, leituraAtual, textoSemLeitura } from '../../hooks/leitura'
import styles from './Sidebar.module.css'

interface NavItem {
  id: string
  label: string
  icon: React.ReactNode
}

const SECAO_GERAL: NavItem[] = [
  { id: 'visao-geral', label: 'Visão Geral', icon: <LayoutDashboard size={16} strokeWidth={1.5} /> },
]

const SECAO_MONITORAMENTO: NavItem[] = [
  { id: 'cpu', label: 'CPU', icon: <Cpu size={16} strokeWidth={1.5} /> },
  { id: 'gpu', label: 'GPU', icon: <Monitor size={16} strokeWidth={1.5} /> },
  { id: 'ram', label: 'RAM', icon: <MemoryStick size={16} strokeWidth={1.5} /> },
  { id: 'disco', label: 'Disco', icon: <HardDrive size={16} strokeWidth={1.5} /> },
  { id: 'rede', label: 'Rede', icon: <Network size={16} strokeWidth={1.5} /> },
]

const SECAO_DIAGNOSTICO: NavItem[] = [
  { id: 'diagnostico', label: 'Diagnóstico', icon: <Stethoscope size={16} strokeWidth={1.5} /> },
]

const SECAO_OTIMIZACOES: NavItem[] = [
  { id: 'otimizacoes', label: 'Otimizações', icon: <SlidersHorizontal size={16} strokeWidth={1.5} /> },
  { id: 'liberar-ram', label: 'Liberar RAM', icon: <Zap size={16} strokeWidth={1.5} /> },
  { id: 'limpeza', label: 'Limpeza de disco', icon: <Eraser size={16} strokeWidth={1.5} /> },
  { id: 'explorar-disco', label: 'Explorar disco', icon: <FolderSearch size={16} strokeWidth={1.5} /> },
]

const SECAO_JOGOS: NavItem[] = [
  { id: 'vai-rodar', label: 'Vai rodar?', icon: <Gamepad2 size={16} strokeWidth={1.5} /> },
]

const SECAO_CONFIG: NavItem[] = [
  { id: 'configuracoes', label: 'Configurações', icon: <Settings size={16} strokeWidth={1.5} /> },
]

interface SidebarProps {
  activeItem: string
  onNavigate: (item: string) => void
}

function NavItemButton({ item, active, onNavigate }: { item: NavItem; active: boolean; onNavigate: (id: string) => void }) {
  return (
    <button
      className={`${styles.navItem} ${active ? styles.navItemActive : ''}`}
      onClick={() => onNavigate(item.id)}
      aria-current={active ? 'page' : undefined}
    >
      <span className={styles.navIcon}>{item.icon}</span>
      <span className={styles.navLabel}>{item.label}</span>
    </button>
  )
}

// Rodapé fixo com temperatura e carga de CPU/GPU (docs/regras-de-negocio.md, Telas)
function RodapeMetricas() {
  const { cpu, gpu } = useMetricas()
  const metricaCpu = leituraAtual(cpu.metrica, cpu.erro)
  const metricaGpu = leituraAtual(gpu.metrica, gpu.erro)
  const semCpu = textoSemLeitura(cpu.metrica !== null, cpu.erro)
  const semGpu = textoSemLeitura(gpu.metrica !== null, gpu.erro)
  const formatar = (valor: number | null | undefined, unidade: string, semLeitura: string) =>
    valor == null ? semLeitura : `${valor.toFixed(0)}${unidade}`

  const itens = [
    { rotulo: 'CPU T', valor: formatar(metricaCpu?.temperatura_c, '°C', semCpu) },
    { rotulo: 'GPU T', valor: formatar(metricaGpu?.temperatura_c, '°C', semGpu) },
    { rotulo: 'CPU %', valor: formatar(metricaCpu?.uso_total, '%', metricaCpu ? INDISPONIVEL : semCpu) },
    { rotulo: 'GPU %', valor: formatar(metricaGpu?.uso_pct, '%', semGpu) },
  ]

  return (
    <div className={styles.footer}>
      {itens.map(({ rotulo, valor }) => (
        <div key={rotulo} className={styles.footerMetrica}>
          <span className={styles.footerLabel}>{rotulo}</span>
          <span className={styles.footerValor}>{valor}</span>
        </div>
      ))}
    </div>
  )
}

// Aviso discreto de versão nova (RN29.7): ícone e texto, abre Configurações
function AvisoVersaoNova({ onNavigate }: { onNavigate: (id: string) => void }) {
  const { fase } = useAtualizacao()
  if (fase.tipo !== 'disponivel' && fase.tipo !== 'baixando' && fase.tipo !== 'pronto') return null
  const texto = fase.tipo === 'pronto' ? `Reiniciar para ${fase.versao}` : `Versão ${fase.versao} disponível`
  return (
    <button className={`${styles.navItem} ${styles.avisoVersao}`} onClick={() => onNavigate('configuracoes')} title={texto}>
      <span className={styles.navIcon}>
        <Download size={16} strokeWidth={1.5} aria-hidden="true" />
      </span>
      <span className={styles.navLabel}>{texto}</span>
    </button>
  )
}

const ITEM_BENCHMARK: NavItem = { id: 'benchmark', label: 'Benchmark de FPS', icon: <Gauge size={16} strokeWidth={1.5} /> }

// A medição de FPS só existe no Windows (RN26). PREMISSA: fora do Windows a entrada aparece
// desativada, com o texto "só no Windows"
function BenchmarkDesativado() {
  return (
    <button className={`${styles.navItem} ${styles.navItemDesativado}`} disabled>
      <span className={styles.navIcon}>
        <Gauge size={16} strokeWidth={1.5} />
      </span>
      <span className={styles.navLabel}>Benchmark de FPS</span>
      <span className={styles.navNota}>só no Windows</span>
    </button>
  )
}

export function Sidebar({ activeItem, onNavigate }: SidebarProps) {
  const plataforma = usePlataforma()
  return (
    <aside className={styles.sidebar}>
      {/* Logotipo — texto único para acessibilidade; "Aí" colorido via span inline */}
      <div className={styles.logo}>
        Otimiza<span className={styles.logoAcento}>Aí</span>
      </div>

      {/* Navegação */}
      <nav className={styles.nav}>
        <span className={styles.secaoLabel}>Geral</span>
        {SECAO_GERAL.map(item => (
          <NavItemButton
            key={item.id}
            item={item}
            active={activeItem === item.id}
            onNavigate={onNavigate}
          />
        ))}

        <span className={styles.secaoLabel}>Monitoramento</span>
        {SECAO_MONITORAMENTO.map(item => (
          <NavItemButton
            key={item.id}
            item={item}
            active={activeItem === item.id}
            onNavigate={onNavigate}
          />
        ))}

        <span className={styles.secaoLabel}>Diagnóstico</span>
        {SECAO_DIAGNOSTICO.map(item => (
          <NavItemButton
            key={item.id}
            item={item}
            active={activeItem === item.id}
            onNavigate={onNavigate}
          />
        ))}

        <span className={styles.secaoLabel}>Otimizações</span>
        {SECAO_OTIMIZACOES.map(item => (
          <NavItemButton
            key={item.id}
            item={item}
            active={activeItem === item.id}
            onNavigate={onNavigate}
          />
        ))}

        <span className={styles.secaoLabel}>Jogos</span>
        {SECAO_JOGOS.map(item => (
          <NavItemButton
            key={item.id}
            item={item}
            active={activeItem === item.id}
            onNavigate={onNavigate}
          />
        ))}
        {plataforma === 'windows' && <NavItemButton item={ITEM_BENCHMARK} active={activeItem === ITEM_BENCHMARK.id} onNavigate={onNavigate} />}
        {plataforma !== null && plataforma !== 'windows' && <BenchmarkDesativado />}

        <span className={styles.secaoLabel}>Sistema</span>
        {SECAO_CONFIG.map(item => (
          <NavItemButton
            key={item.id}
            item={item}
            active={activeItem === item.id}
            onNavigate={onNavigate}
          />
        ))}
      </nav>

      <AvisoVersaoNova onNavigate={onNavigate} />
      <RodapeMetricas />
    </aside>
  )
}
