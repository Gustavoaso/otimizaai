import {
  LayoutDashboard,
  Cpu,
  Monitor,
  MemoryStick,
  HardDrive,
  Network,
  Settings,
} from 'lucide-react'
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

export function Sidebar({ activeItem, onNavigate }: SidebarProps) {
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

      {/* Footer strip com métricas estáticas */}
      <div className={styles.footer}>
        <div className={styles.footerMetrica}>
          <span className={styles.footerLabel}>CPU T</span>
          {/* PREMISSA: valores estáticos até a etapa 3 implementar coleta real */}
          <span className={styles.footerValor}>71°C</span>
        </div>
        <div className={styles.footerMetrica}>
          <span className={styles.footerLabel}>GPU T</span>
          <span className={styles.footerValor}>65°C</span>
        </div>
        <div className={styles.footerMetrica}>
          <span className={styles.footerLabel}>CPU %</span>
          <span className={styles.footerValor}>72%</span>
        </div>
        <div className={styles.footerMetrica}>
          <span className={styles.footerLabel}>GPU %</span>
          <span className={styles.footerValor}>58%</span>
        </div>
      </div>
    </aside>
  )
}
