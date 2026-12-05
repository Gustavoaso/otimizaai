import { useState, useEffect } from 'react'
import { Sidebar } from './components/Sidebar/Sidebar'
import { Header } from './components/Header/Header'
import { Dashboard } from './screens/Dashboard/Dashboard'
import { Configuracoes } from './screens/Configuracoes/Configuracoes'
import { DetalheCpu } from './screens/Detalhe/DetalheCpu'
import { DetalheGpu } from './screens/Detalhe/DetalheGpu'
import { DetalheRam } from './screens/Detalhe/DetalheRam'
import { DetalheDisco } from './screens/Detalhe/DetalheDisco'
import { DetalheRede } from './screens/Detalhe/DetalheRede'
import { ProvedorMetricas } from './hooks/ProvedorMetricas'
import styles from './App.module.css'

const TITULOS_TELA: Record<string, string> = {
  'visao-geral': 'Visão Geral',
  cpu: 'CPU',
  gpu: 'GPU',
  ram: 'RAM',
  disco: 'Disco',
  rede: 'Rede',
  configuracoes: 'Configurações',
}

const TELAS: Record<string, () => React.JSX.Element> = {
  'visao-geral': Dashboard,
  cpu: DetalheCpu,
  gpu: DetalheGpu,
  ram: DetalheRam,
  disco: DetalheDisco,
  rede: DetalheRede,
  configuracoes: Configuracoes,
}

function App() {
  const [itemAtivo, setItemAtivo] = useState('visao-geral')
  const [ultimaAtualizacao, setUltimaAtualizacao] = useState<Date | null>(new Date())

  useEffect(() => {
    // Atualiza o timestamp a cada segundo para simular feed ao vivo
    const intervalo = setInterval(() => {
      setUltimaAtualizacao(new Date())
    }, 1000)
    return () => clearInterval(intervalo)
  }, [])

  const titulo = TITULOS_TELA[itemAtivo] ?? 'Visão Geral'

  const Tela = TELAS[itemAtivo] ?? Dashboard

  return (
    <div className={styles.appLayout}>
      <Sidebar activeItem={itemAtivo} onNavigate={setItemAtivo} />
      <main className={styles.conteudo}>
        <Header title={titulo} lastUpdate={ultimaAtualizacao} />
        <div className={styles.tela}>
          {/* A coleta fica acima das telas: trocar de tela não interrompe o histórico */}
          <ProvedorMetricas>
            <Tela />
          </ProvedorMetricas>
        </div>
      </main>
    </div>
  )
}

export default App
