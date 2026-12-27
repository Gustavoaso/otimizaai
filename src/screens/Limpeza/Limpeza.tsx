import { useState } from 'react'
import { AlertTriangle, Eraser, History, Power, RefreshCw, Search } from 'lucide-react'
import { Abas, type ItemAba } from '../../components/Abas/Abas'
import { BarraDeterminada } from '../../components/Progresso/BarraDeterminada'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import { formatarMb } from '../../hooks/limpeza'
import { useHistoricoLimpeza, useLimpeza } from '../../hooks/useLimpeza'
import { Automatica } from './Automatica'
import { Historico } from './Historico'
import { ResultadoDesfeito, ResultadoMover } from './Resultado'
import { Sugestoes } from './Sugestoes'
import styles from './Limpeza.module.css'

type Aba = 'sugestoes' | 'historico' | 'automatica'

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

  const limpezas = historico.tipo === 'pronto' ? historico.registros.length : 0
  const abas: ItemAba<Aba>[] = [
    { id: 'sugestoes', titulo: 'Sugestões', Icone: Search },
    { id: 'historico', titulo: 'Histórico', Icone: History, contador: limpezas || undefined },
    { id: 'automatica', titulo: 'Automática', Icone: Power },
  ]

  return (
    <div className={styles.pagina}>
      {/* O título "Limpeza de disco" já está no cabeçalho do app (App.tsx): aqui só o subtítulo e, numa linha própria, as abas */}
      <div className={styles.topoPagina}>
        <div className={styles.muted}>{subtitulo}</div>
      </div>
      <Abas abas={abas} ativa={aba} onEscolher={setAba} rotulo="Seções da Limpeza" />

      {/* display: contents mantém o layout; a classe anima os filhos ao trocar de aba (D-094) */}
      <div key={aba} className="mv-painel" style={{ display: 'contents' }}>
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
              <BarraIndeterminada rotulo="Analisando" comTempo />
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
              {limpeza.progresso ? (
                <>
                  <BarraDeterminada rotulo="Trabalhando" feitos={limpeza.progresso.feitos} total={limpeza.progresso.total} />
                  <p className={styles.muted}>{formatarMb(limpeza.progresso.bytes)} liberados até agora</p>
                </>
              ) : (
                <BarraIndeterminada rotulo="Trabalhando" comTempo />
              )}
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
    </div>
  )
}
