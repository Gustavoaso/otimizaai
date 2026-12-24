import {
  Activity,
  ChartPie,
  Clock,
  Cpu,
  Download,
  Gamepad2,
  HardDrive,
  LayoutDashboard,
  MemoryStick,
  Monitor,
  SlidersHorizontal,
  Timer,
  Trash2,
  Wifi,
  Wind,
  Zap,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { useAtualizacao } from '../../hooks/atualizacao'
import { usePlataforma } from '../../hooks/usePlataforma'
import { formatarGravado, useContagensSidebar, useTempoGravado } from '../../hooks/useResumoSidebar'
import styles from './Sidebar.module.css'

// Itens e grupos do mockup R2 (docs/mockups/redesign2-r2-2026-12-20.html): ícones Lucide, 17 px
interface NavItem {
  id: string
  label: string
  Icone: LucideIcon
}

interface Grupo {
  rotulo: string
  itens: NavItem[]
}

const ITEM_BENCHMARK: NavItem = { id: 'benchmark', label: 'Benchmark de FPS', Icone: Timer }

const GRUPOS: Grupo[] = [
  {
    rotulo: 'Monitoramento',
    itens: [
      { id: 'visao-geral', label: 'Visão Geral', Icone: LayoutDashboard },
      { id: 'cpu', label: 'CPU', Icone: Cpu },
      { id: 'gpu', label: 'GPU', Icone: Monitor },
      { id: 'ram', label: 'RAM', Icone: MemoryStick },
      { id: 'disco', label: 'Disco', Icone: HardDrive },
      { id: 'rede', label: 'Rede', Icone: Wifi },
    ],
  },
  {
    rotulo: 'Ferramentas',
    itens: [
      { id: 'diagnostico', label: 'Diagnóstico', Icone: Activity },
      { id: 'otimizacoes', label: 'Otimizações', Icone: Zap },
      { id: 'liberar-ram', label: 'Liberar RAM', Icone: Wind },
      { id: 'limpeza', label: 'Limpeza de disco', Icone: Trash2 },
      { id: 'explorar-disco', label: 'Explorar disco', Icone: ChartPie },
    ],
  },
  {
    rotulo: 'Jogos',
    itens: [{ id: 'vai-rodar', label: 'Vai rodar?', Icone: Gamepad2 }],
  },
  {
    rotulo: 'Sistema',
    itens: [{ id: 'configuracoes', label: 'Configurações', Icone: SlidersHorizontal }],
  },
]

interface SidebarProps {
  activeItem: string
  onNavigate: (item: string) => void
}

function NavItemButton({
  item,
  active,
  onNavigate,
  contagem,
  unidade,
}: {
  item: NavItem
  active: boolean
  onNavigate: (id: string) => void
  contagem?: number | null
  unidade?: [singular: string, plural: string]
}) {
  const { Icone } = item
  const comContagem = contagem != null && contagem > 0
  return (
    <button
      type="button"
      className={`${styles.ni} ${active ? styles.on : ''}`}
      onClick={() => onNavigate(item.id)}
      aria-current={active ? 'page' : undefined}
      // Na barra estreita só o ícone aparece: o nome fica no título e no rótulo
      title={item.label}
      aria-label={comContagem && unidade ? `${item.label}, ${contagem} ${contagem === 1 ? unidade[0] : unidade[1]}` : undefined}
    >
      <Icone size={17} strokeWidth={1.9} aria-hidden="true" />
      <span className={styles.nl}>{item.label}</span>
      {comContagem && (
        <em className={styles.cnt} aria-hidden="true">
          {contagem}
        </em>
      )}
    </button>
  )
}

// Aviso discreto de versão nova (RN29.7): ícone e texto, abre Configurações
function AvisoVersaoNova({ onNavigate }: { onNavigate: (id: string) => void }) {
  const { fase } = useAtualizacao()
  if (fase.tipo !== 'disponivel' && fase.tipo !== 'baixando' && fase.tipo !== 'pronto') return null
  const texto = fase.tipo === 'pronto' ? `Reiniciar para ${fase.versao}` : `Versão ${fase.versao} disponível`
  return (
    <button type="button" className={`${styles.ni} ${styles.avisoVersao}`} onClick={() => onNavigate('configuracoes')} title={texto}>
      <Download size={17} strokeWidth={1.9} aria-hidden="true" />
      <span className={styles.nl}>{texto}</span>
    </button>
  )
}

// A medição de FPS só existe no Windows (RN26). PREMISSA: fora do Windows a entrada aparece
// desativada, com o texto "só no Windows"
function BenchmarkDesativado() {
  return (
    <button type="button" className={`${styles.ni} ${styles.desativado}`} disabled title="Benchmark de FPS: só no Windows">
      <Timer size={17} strokeWidth={1.9} aria-hidden="true" />
      <span className={styles.nl}>Benchmark de FPS</span>
      <span className={styles.nota}>só no Windows</span>
    </button>
  )
}

// Rodapé do mockup: quanto do histórico de 24 h já está gravado (RN02)
function RodapeHistorico() {
  const tempo = useTempoGravado()
  const texto =
    tempo.estado === 'pronto'
      ? `${formatarGravado(tempo.segundos)} gravados`
      : tempo.estado === 'carregando'
        ? 'Lendo histórico…'
        : 'Histórico indisponível'
  return (
    <div className={styles.sbf}>
      <span className={styles.sbfLinha}>
        <Clock size={14} strokeWidth={1.9} aria-hidden="true" />
        Histórico 24 h
      </span>
      <span className={styles.mono}>{texto}</span>
    </div>
  )
}

export function Sidebar({ activeItem, onNavigate }: SidebarProps) {
  const plataforma = usePlataforma()
  const contagens = useContagensSidebar(activeItem)
  const contagemDe = (id: string) => (id === 'diagnostico' ? contagens.diagnostico : id === 'otimizacoes' ? contagens.otimizacoes : null)
  const unidadeDe = (id: string): [string, string] => (id === 'diagnostico' ? ['achado', 'achados'] : ['ajuste pendente', 'ajustes pendentes'])

  return (
    <aside className={styles.sb}>
      <div className={styles.brand}>
        <span className={styles.mk} aria-hidden="true" />
        <span className={styles.bn}>OtimizaAí</span>
      </div>

      <nav className={styles.nav} aria-label="Principal">
        {GRUPOS.map((grupo) => (
          <div key={grupo.rotulo} role="group" aria-label={grupo.rotulo}>
            <div className={styles.grp}>
              <span>{grupo.rotulo}</span>
            </div>
            {grupo.itens.map((item) => (
              <NavItemButton
                key={item.id}
                item={item}
                active={activeItem === item.id}
                onNavigate={onNavigate}
                contagem={contagemDe(item.id)}
                unidade={unidadeDe(item.id)}
              />
            ))}
            {grupo.rotulo === 'Jogos' && plataforma === 'windows' && (
              <NavItemButton item={ITEM_BENCHMARK} active={activeItem === ITEM_BENCHMARK.id} onNavigate={onNavigate} />
            )}
            {grupo.rotulo === 'Jogos' && plataforma !== null && plataforma !== 'windows' && <BenchmarkDesativado />}
          </div>
        ))}
      </nav>

      <AvisoVersaoNova onNavigate={onNavigate} />
      <RodapeHistorico />
    </aside>
  )
}
