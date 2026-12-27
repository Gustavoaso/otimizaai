import { useState } from 'react'
import { AlertTriangle, Eraser, RefreshCw, Search } from 'lucide-react'
import { useHistoricoLimpeza, useLimpeza } from '../../hooks/useLimpeza'
import { Automatica } from './Automatica'
import { Historico } from './Historico'
import { ResultadoDesfeito, ResultadoMover } from './Resultado'
import { Sugestoes } from './Sugestoes'
import styles from './Limpeza.module.css'

type Aba = 'sugestoes' | 'historico' | 'automatica'

const ABAS: { id: Aba; titulo: string }[] = [
  { id: 'sugestoes', titulo: 'Sugestões' },
  { id: 'historico', titulo: 'Histórico' },
  { id: 'automatica', titulo: 'Automática' },
]

export function Limpeza() {
  const limpeza = useLimpeza()
  const { fase } = limpeza
  const [aba, setAba] = useState<Aba>('sugestoes')
  // Recarrega o histórico quando uma ação termina
  const historico = useHistoricoLimpeza(fase.tipo)

  const desfazer = (id: number) => {
    setAba('sugestoes')
    void limpeza.desfazer(id)
  }

  const subtitulo =
    fase.tipo === 'sugestoes'
      ? 'Sugestões com motivo e nível de confiança. Nada é apagado de vez sem você confirmar.'
      : fase.tipo === 'analisando'
        ? 'Analisando as pastas de limpeza. Só leitura.'
        : fase.tipo === 'resultado' || fase.tipo === 'desfeito'
          ? 'Limpeza concluída.'
          : ''

  return (
    <div className={styles.pagina}>
      <div className={styles.rolagem} style={{ flex: 'none', paddingBottom: 0, overflow: 'visible' }}>
        <div className={styles.cabecalho} style={{ marginBottom: 0 }}>
          {/* O título "Limpeza de disco" já está no cabeçalho do app (App.tsx): aqui só o subtítulo */}
          <div className={styles.muted}>{subtitulo}</div>
          <div className={styles.abas} role="tablist" aria-label="Seções da Limpeza">
            {ABAS.map(a => (
              <button
                key={a.id}
                type="button"
                role="tab"
                aria-selected={aba === a.id}
                className={`${styles.aba} ${aba === a.id ? styles.abaAtiva : ''}`}
                onClick={() => setAba(a.id)}
              >
                {a.titulo}
              </button>
            ))}
          </div>
        </div>
      </div>

      {aba === 'historico' && <Historico estado={historico} onDesfazer={desfazer} />}
      {aba === 'automatica' && <Automatica />}
      {aba === 'sugestoes' && (
        <>
          {fase.tipo === 'analisando' && (
            <div className={styles.centro} role="status">
              <span className={styles.circulo}>
                <Search size={24} strokeWidth={1.5} aria-hidden="true" />
              </span>
              <h2 className={styles.h2}>Analisando…</h2>
              <p className={styles.muted}>O app lê só nomes, tamanhos e datas. Nada é alterado.</p>
              <div className={styles.progresso} role="progressbar" aria-label="Analisando">
                <i />
              </div>
            </div>
          )}

          {fase.tipo === 'erro' && (
            <div className={styles.centro}>
              <span className={styles.circulo}>
                <AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />
              </span>
              <h2 className={styles.h2}>Não foi possível analisar</h2>
              <p role="alert" className={styles.muted}>{fase.mensagem}</p>
              <button type="button" className={styles.botao} onClick={limpeza.analisar}>
                <RefreshCw size={14} aria-hidden="true" />
                Tentar de novo
              </button>
            </div>
          )}

          {fase.tipo === 'sugestoes' && fase.plano.itens.length === 0 && (
            <div className={styles.centro}>
              <span className={styles.circulo}>
                <Eraser size={24} strokeWidth={1.5} aria-hidden="true" />
              </span>
              <h2 className={styles.h2}>Nada para limpar</h2>
              <p className={styles.muted}>Não achei temporários, caches ou relatórios antigos.</p>
              <button type="button" className={styles.botao} onClick={limpeza.analisar}>
                <RefreshCw size={14} aria-hidden="true" />
                Analisar de novo
              </button>
            </div>
          )}

          {fase.tipo === 'sugestoes' && fase.plano.itens.length > 0 && (
            <Sugestoes
              plano={fase.plano}
              selecionados={limpeza.selecionados}
              erroAcao={limpeza.erroAcao}
              onAlternarItem={limpeza.alternarItem}
              onMarcarCategoria={limpeza.marcarCategoria}
              onMover={limpeza.moverParaLixeira}
              onApagarDeVez={limpeza.apagarDeVez}
            />
          )}

          {fase.tipo === 'executando' && (
            <div className={styles.centro} role="status">
              <span className={styles.circulo}>
                <Eraser size={24} strokeWidth={1.5} aria-hidden="true" />
              </span>
              <h2 className={styles.h2}>Trabalhando…</h2>
              <p className={styles.muted}>Confira o resultado quando terminar. Não feche o app.</p>
              <div className={styles.progresso} role="progressbar" aria-label="Trabalhando">
                <i />
              </div>
            </div>
          )}

          {fase.tipo === 'resultado' && (
            <ResultadoMover
              modo={fase.modo}
              resultado={fase.resultado}
              erro={limpeza.erroAcao}
              onDesfazer={() => desfazer(fase.resultado.limpeza_id)}
              onConcluir={limpeza.analisar}
            />
          )}

          {fase.tipo === 'desfeito' && <ResultadoDesfeito resultado={fase.resultado} onConcluir={limpeza.analisar} />}
        </>
      )}
    </div>
  )
}
