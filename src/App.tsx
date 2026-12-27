import { useState } from 'react'
import { Sidebar } from './components/Sidebar/Sidebar'
import { Header } from './components/Header/Header'
import { Dashboard } from './screens/Dashboard/Dashboard'
import { Configuracoes } from './screens/Configuracoes/Configuracoes'
import { DetalheCpu } from './screens/Detalhe/DetalheCpu'
import { DetalheGpu } from './screens/Detalhe/DetalheGpu'
import { DetalheRam } from './screens/Detalhe/DetalheRam'
import { DetalheDisco } from './screens/Detalhe/DetalheDisco'
import { DetalheRede } from './screens/Detalhe/DetalheRede'
import { ExplorarDisco } from './screens/ExplorarDisco/ExplorarDisco'
import { Limpeza } from './screens/Limpeza/Limpeza'
import { VaiRodar } from './screens/VaiRodar/VaiRodar'
import { Benchmark } from './screens/Benchmark/Benchmark'
import { Diagnostico } from './screens/Diagnostico/Diagnostico'
import { Otimizacoes } from './screens/Otimizacoes/Otimizacoes'
import { LiberarRam } from './screens/Otimizacoes/LiberarRam'
import { AvisoHistorico } from './components/AvisoHistorico/AvisoHistorico'
import { ProvedorMetricas } from './hooks/ProvedorMetricas'
import { ProvedorLimiares } from './hooks/ProvedorLimiares'
import { ProvedorAtualizacao } from './hooks/ProvedorAtualizacao'
import { AvisoAtualizacao } from './components/AvisoAtualizacao/AvisoAtualizacao'
import { ProvedorTema } from './hooks/ProvedorTema'
import { ProvedorExplorar } from './hooks/ProvedorExplorar'
import { useMetricas } from './hooks/metricas'
import { useAvisoSemanalLimpeza } from './hooks/useAvisoLimpeza'
import styles from './App.module.css'

const TITULOS_TELA: Record<string, string> = {
  'visao-geral': 'Visão Geral',
  cpu: 'CPU',
  gpu: 'GPU',
  ram: 'RAM',
  disco: 'Disco',
  rede: 'Rede',
  diagnostico: 'Diagnóstico',
  otimizacoes: 'Otimizações',
  'liberar-ram': 'Liberar RAM',
  limpeza: 'Limpeza de disco',
  'explorar-disco': 'Explorar disco',
  'vai-rodar': 'Vai rodar?',
  benchmark: 'Benchmark de FPS',
  configuracoes: 'Configurações',
}

// Benchmark e Diagnóstico precisam trocar de tela (links para outras telas)
const TELAS: Record<string, (props: { onNavegar: (id: string) => void }) => React.JSX.Element> = {
  'visao-geral': Dashboard,
  cpu: DetalheCpu,
  gpu: DetalheGpu,
  ram: DetalheRam,
  disco: DetalheDisco,
  rede: DetalheRede,
  diagnostico: Diagnostico,
  otimizacoes: Otimizacoes,
  'liberar-ram': LiberarRam,
  limpeza: Limpeza,
  'explorar-disco': ExplorarDisco,
  'vai-rodar': VaiRodar,
  benchmark: Benchmark,
  configuracoes: Configuracoes,
}

// Horário da leitura mais recente que de fato respondeu, de qualquer métrica
function Cabecalho({ titulo }: { titulo: string }) {
  const horarios = Object.values(useMetricas()).flatMap(({ lidoEm }) => (lidoEm ? [lidoEm.getTime()] : []))
  const ultima = horarios.length > 0 ? new Date(Math.max(...horarios)) : null

  return <Header title={titulo} lastUpdate={ultima} />
}

function App() {
  const [itemAtivo, setItemAtivo] = useState('visao-geral')
  // O aviso semanal da Limpeza roda em qualquer tela
  useAvisoSemanalLimpeza()

  const titulo = TITULOS_TELA[itemAtivo] ?? 'Visão Geral'

  const Tela = TELAS[itemAtivo] ?? Dashboard

  return (
    // A coleta fica acima de tudo: sidebar e cabeçalho leem o mesmo polling das telas
    <ProvedorTema>
    <ProvedorAtualizacao>
    <ProvedorLimiares>
      <ProvedorMetricas>
      {/* Acima das telas: a varredura segue em segundo plano ao trocar de tela */}
      <ProvedorExplorar>
        <div className={styles.appLayout}>
          <Sidebar activeItem={itemAtivo} onNavigate={setItemAtivo} />
          <main className={styles.conteudo}>
            {/* Visão Geral e CPU têm cabeçalho próprio (mockup R2): título, estado da coleta e janela do gráfico */}
            {itemAtivo !== 'visao-geral' && itemAtivo !== 'cpu' && <Cabecalho titulo={titulo} />}
            <AvisoHistorico />
            <AvisoAtualizacao />
            <div key={itemAtivo} className={`${styles.tela} mv-tela`}>
              <Tela onNavegar={setItemAtivo} />
            </div>
          </main>
        </div>
      </ProvedorExplorar>
      </ProvedorMetricas>
    </ProvedorLimiares>
    </ProvedorAtualizacao>
    </ProvedorTema>
  )
}

export default App
