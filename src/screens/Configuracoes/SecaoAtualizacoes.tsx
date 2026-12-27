import { useState } from 'react'
import { AlertTriangle, Check, Download, Loader, RefreshCw } from 'lucide-react'
import { porcentagem, TEXTO_SEM_SUPORTE, useAtualizacao } from '../../hooks/atualizacao'
import { classeGirar } from '../../components/Progresso/BarraIndeterminada'
import styles from './Configuracoes.module.css'

// Seção "Atualizações" (RN29): versão, verificar, instalar com progresso e reiniciar. Estado sempre com ícone e texto.
export function SecaoAtualizacoes() {
  const { suportado, versaoAtual, fase, erro, config, verificar, instalar, reiniciar, definirAutomatica } =
    useAtualizacao()
  const [erroConfig, setErroConfig] = useState<string | null>(null)
  const ocupado = fase.tipo === 'verificando' || fase.tipo === 'baixando'

  async function aoAlternar(valor: boolean) {
    setErroConfig(await definirAutomatica(valor))
  }

  return (
    <section className={styles.secao} aria-labelledby="titulo-atualizacoes">
      <h2 id="titulo-atualizacoes" className={styles.titulo}>
        Atualizações
      </h2>
      <p className={styles.descricao}>
        Versão atual: <span className={styles.mono}>{versaoAtual ?? '—'}</span>
      </p>

      {suportado === false && (
        <p role="status" className={styles.descricao}>
          {TEXTO_SEM_SUPORTE}
        </p>
      )}
      {suportado === true && (
        <>
          <label className={styles.opcao}>
            <input
              type="checkbox"
              checked={config?.automatica === true}
              disabled={config === null}
              onChange={(e) => void aoAlternar(e.target.checked)}
            />
            Verificar atualizações automaticamente
          </label>
          <p className={styles.descricao}>
            Só consulta o número da versão no GitHub (o GitHub vê o seu IP), ao abrir o app e a cada 6 horas. Nada é baixado
            nem instalado sem o seu clique.
          </p>
          {erroConfig && (
            <p role="alert" className={styles.erros}>
              <AlertTriangle size={14} strokeWidth={1.5} aria-hidden="true" /> {erroConfig}
            </p>
          )}

          <div className={styles.botoes}>
            <button type="button" className={styles.botao} onClick={() => void verificar()} disabled={ocupado || fase.tipo === 'pronto'}>
              <RefreshCw size={14} strokeWidth={1.5} aria-hidden="true" /> Verificar agora
            </button>
          </div>

          {fase.tipo === 'verificando' && (
            <p role="status" className={styles.descricao}>
              <Loader size={14} strokeWidth={1.5} className={classeGirar} aria-hidden="true" /> Verificando…
            </p>
          )}
          {fase.tipo === 'atualizado' && (
            <p role="status" className={styles.sucesso}>
              <Check size={14} strokeWidth={2} aria-hidden="true" /> Você está na versão mais recente.
            </p>
          )}

          {fase.tipo === 'disponivel' && (
            <div role="status" className={styles.cartaoAtualizacao}>
              <p className={styles.descricao}>
                <Download size={14} strokeWidth={1.5} aria-hidden="true" /> Versão nova disponível:{' '}
                <span className={styles.mono}>{fase.versao}</span> (atual: <span className={styles.mono}>{versaoAtual ?? '—'}</span>)
              </p>
              {fase.notas && <pre className={styles.notas}>{fase.notas}</pre>}
              <div className={styles.botoes}>
                <button type="button" className={styles.botaoPrimario} onClick={() => void instalar()}>
                  Baixar e instalar
                </button>
              </div>
            </div>
          )}

          {fase.tipo === 'baixando' && <ProgressoDownload baixado={fase.baixado} total={fase.total} versao={fase.versao} />}

          {fase.tipo === 'pronto' && (
            <div role="status" className={styles.cartaoAtualizacao}>
              <p className={styles.sucesso}>
                <Check size={14} strokeWidth={2} aria-hidden="true" /> Versão {fase.versao} instalada. Reinicie para concluir.
              </p>
              <div className={styles.botoes}>
                <button type="button" className={styles.botaoPrimario} onClick={() => void reiniciar()}>
                  Reiniciar para concluir
                </button>
              </div>
            </div>
          )}

          {erro && (
            <p role="alert" className={styles.erros}>
              <AlertTriangle size={14} strokeWidth={1.5} aria-hidden="true" /> {erro}
            </p>
          )}
        </>
      )}
    </section>
  )
}

function ProgressoDownload({ baixado, total, versao }: { baixado: number; total: number | null; versao: string }) {
  const pct = porcentagem(baixado, total)
  return (
    <div className={styles.cartaoAtualizacao}>
      <p className={styles.descricao}>
        <Loader size={14} strokeWidth={1.5} className={classeGirar} aria-hidden="true" /> Baixando a versão <span className={styles.mono}>{versao}</span>:{' '}
        {pct === null ? 'baixando…' : `${pct}%`}
      </p>
      <progress
        className={styles.progresso}
        max={100}
        {...(pct === null ? {} : { value: pct })}
        aria-label="Progresso do download"
      />
    </div>
  )
}
