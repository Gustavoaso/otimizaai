import { useState } from 'react'
import { Gauge, RefreshCw, TriangleAlert } from 'lucide-react'
import type { SituacaoPresentMon } from '../../hooks/benchmark'
import base from '../VaiRodar/VaiRodar.module.css'
import styles from './Benchmark.module.css'

/** Estado 7: fora do Windows */
export function Indisponivel({ plataforma, onNavegar }: { plataforma: string; onNavegar?: ((id: string) => void) | undefined }) {
  const nome = plataforma === 'macos' ? 'macOS' : plataforma === 'linux' ? 'Linux' : 'este sistema'
  return (
    <div className={base.vazio}>
      <span className={base.anel}>
        <Gauge size={22} aria-hidden="true" />
      </span>
      <h2 className={base.h2}>Benchmark de FPS só existe no Windows</h2>
      <p className={base.muted}>
        A medição usa o PresentMon, que só funciona no Windows. No {nome} esta tela fica indisponível nesta versão.
      </p>
      <div className={base.acoes}>
        <button type="button" className={base.botao} onClick={() => onNavegar?.('vai-rodar')}>
          Abrir Vai rodar?
        </button>
        <button type="button" className={base.botao} onClick={() => onNavegar?.('visao-geral')}>
          Voltar
        </button>
      </div>
    </div>
  )
}

const TITULO_PRESENTMON: Record<Exclude<SituacaoPresentMon, 'ok'>, { titulo: string; texto: string }> = {
  ausente: {
    titulo: 'PresentMon não encontrado',
    texto: 'O componente de medição não está na pasta do app. Um antivírus pode tê-lo removido. Sem ele não dá para medir FPS.',
  },
  divergente: {
    titulo: 'PresentMon com checksum diferente',
    texto: 'O arquivo da pasta do app não é o PresentMon que veio no instalador, então o app não o executa. Sem ele não dá para medir FPS.',
  },
  ilegivel: {
    titulo: 'PresentMon não pôde ser lido',
    texto: 'O app não conseguiu abrir o componente de medição para conferi-lo. Sem ele não dá para medir FPS.',
  },
}

/** Estado 8, parte 1: PresentMon ausente ou diferente. Nada foi alterado no PC */
export function ErroPresentMon({ situacao, onVerificar }: { situacao: Exclude<SituacaoPresentMon, 'ok'>; onVerificar: () => void }) {
  const [aberto, setAberto] = useState(false)
  const { titulo, texto } = TITULO_PRESENTMON[situacao]
  return (
    <div className={base.caixaCritica} role="alert">
      <TriangleAlert size={18} aria-hidden="true" />
      <div>
        <h2 className={base.h2}>{titulo}</h2>
        <p className={base.muted}>{texto}</p>
        <div className={base.acoes}>
          <button type="button" className={`${base.botao} ${base.pequeno}`} onClick={onVerificar}>
            <RefreshCw size={13} aria-hidden="true" />
            Verificar de novo
          </button>
          <button type="button" className={`${base.botao} ${base.pequeno}`} aria-expanded={aberto} onClick={() => setAberto(a => !a)}>
            Como resolver
          </button>
        </div>
        {aberto && (
          <p className={base.muted}>
            Reinstale o OtimizaAí com o instalador oficial. Se um antivírus removeu o PresentMon, libere a pasta do app e use "Verificar de novo".
          </p>
        )}
      </div>
    </div>
  )
}

/** Estado 8, parte 2: a medição parou. Âmbar: é algo que se repete e não bloqueia o app */
export function ErroInterrompida({ aosS, motivo, onRepetir }: { aosS: number; motivo: string; onRepetir: () => void }) {
  return (
    <div className={styles.caixaAviso} role="alert">
      <TriangleAlert size={18} aria-hidden="true" />
      <div>
        <h2 className={base.h2}>Medição interrompida aos {aosS} s</h2>
        <p className={base.muted}>{motivo}</p>
        <button type="button" className={`${base.botao} ${base.pequeno}`} onClick={onRepetir}>
          <RefreshCw size={13} aria-hidden="true" />
          Medir de novo
        </button>
      </div>
    </div>
  )
}
