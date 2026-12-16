import { useState } from 'react'
import { Check, CircleHelp, Gauge, RefreshCw, Search, SlidersHorizontal, TriangleAlert } from 'lucide-react'
import { precisaEscolherPlaca, type Avaliacao, type JogoResumo } from '../../hooks/jogos'
import { useVaiRodar } from '../../hooks/useVaiRodar'
import { Capa } from './Capa'
import { EscolherPlaca } from './EscolherPlaca'
import { TabelaCriterios, Veredicto, Semaforo } from './Resultado'
import styles from './VaiRodar.module.css'

function LinhaJogo({ jogo, detectado, onEscolher }: { jogo: JogoResumo; detectado: boolean; onEscolher: (j: JogoResumo) => void }) {
  return (
    <li>
      <button type="button" className={styles.linhaBotao} onClick={() => onEscolher(jogo)}>
        <Capa key={jogo.id} jogo={jogo} />
        <span className={styles.colunaNome}>
          <span className={styles.gn}>{jogo.nome}</span>
          <span className={styles.muted}>
            {jogo.genero} · {jogo.ano}
          </span>
        </span>
        {detectado && (
          <span className={`${styles.chip} ${styles.chipNeutro}`}>
            <Check size={12} strokeWidth={2} aria-hidden="true" />
            Detectado neste PC
          </span>
        )}
      </button>
    </li>
  )
}

function CabecalhoJogo({ jogo }: { jogo: JogoResumo }) {
  return (
    <div className={styles.jogoAtual}>
      <Capa key={jogo.id} jogo={jogo} grande />
      <div>
        <div className={styles.gn}>{jogo.nome}</div>
        <div className={styles.muted}>
          {jogo.genero} · {jogo.ano}
        </div>
      </div>
    </div>
  )
}

/** Texto técnico do erro: escondido até a pessoa pedir */
function VerDetalhes({ texto }: { texto: string }) {
  const [aberto, setAberto] = useState(false)
  return (
    <>
      <button type="button" className={`${styles.botao} ${styles.pequeno}`} aria-expanded={aberto} onClick={() => setAberto(a => !a)}>
        {aberto ? 'Esconder detalhes' : 'Ver detalhes'}
      </button>
      {aberto && <p className={`${styles.muted} ${styles.detalhe}`}>{texto}</p>}
    </>
  )
}

function Rodape({ versao }: { versao: string }) {
  return <p className={styles.muted}>Requisitos do catálogo do app (versão {versao}). A comparação funciona sem internet; só a capa do jogo vem da loja.</p>
}

export function VaiRodar() {
  const v = useVaiRodar()
  const { fase, busca } = v
  const buscando = v.consulta.trim() !== ''
  const semResultado = buscando && busca !== null && busca.jogos.length === 0

  return (
    <div className={styles.pagina}>
      <div className={styles.rolagem}>
        <p className={styles.muted}>Compare este computador com os requisitos de um jogo. Nada é enviado: o catálogo vem dentro do app.</p>

        <section className={styles.card} aria-label="Buscar jogo">
          <div className={styles.busca}>
            <Search size={15} aria-hidden="true" />
            <input
              type="search"
              className={styles.entrada}
              aria-label="Buscar jogo no catálogo do app"
              placeholder="Buscar jogo no catálogo do app"
              value={v.consulta}
              onChange={e => v.setConsulta(e.target.value)}
            />
          </div>

          {v.erroBusca && <p role="alert" className={styles.muted}>Não foi possível ler o catálogo do app. Tente de novo.</p>}

          {fase.tipo === 'nenhum' && busca && busca.jogos.length > 0 && (
            <>
              <div className={styles.eyebrow}>{buscando ? 'Resultados' : 'Jogos do catálogo'}</div>
              <ul className={styles.lista}>
                {busca.jogos.map(j => (
                  <LinhaJogo key={j.id} jogo={j} detectado={v.detectados.has(j.id)} onEscolher={v.escolherJogo} />
                ))}
              </ul>
            </>
          )}

          {fase.tipo === 'nenhum' && semResultado && (
            <div className={styles.vazio}>
              <span className={styles.anel}>
                <Search size={22} aria-hidden="true" />
              </span>
              <h2 className={styles.h2}>Nenhum jogo encontrado para "{v.consulta.trim()}"</h2>
              <p className={styles.muted}>O catálogo do app só tem jogos com requisitos oficiais conferidos. Ele não busca na internet.</p>
              {busca.parecidos.length > 0 && (
                <>
                  <div className={styles.eyebrow}>Você quis dizer</div>
                  <ul className={`${styles.lista} ${styles.listaLarga}`}>
                    {busca.parecidos.map(j => (
                      <LinhaJogo key={j.id} jogo={j} detectado={v.detectados.has(j.id)} onEscolher={v.escolherJogo} />
                    ))}
                  </ul>
                </>
              )}
              <div className={styles.acoes}>
                <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={() => v.setConsulta('')}>
                  Limpar busca
                </button>
                <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={() => v.setConsulta('')}>
                  Ver todos os jogos
                </button>
              </div>
            </div>
          )}

          {fase.tipo === 'nenhum' && !buscando && (
            <div className={styles.legenda}>
              <div className={styles.eyebrow}>Como ler o resultado</div>
              <Semaforo veredito={null} />
            </div>
          )}

          {fase.tipo !== 'nenhum' && <CabecalhoJogo jogo={fase.tipo === 'resultado' ? fase.avaliacao.jogo : fase.jogo} />}

          {fase.tipo === 'avaliando' && (
            <p role="status" className={styles.muted}>Lendo o hardware e comparando…</p>
          )}

          {fase.tipo === 'resultado' && !fase.avaliacao.erro_leitura && <Veredicto avaliacao={fase.avaliacao} />}
        </section>

        {fase.tipo === 'erro' && (
          <div className={styles.caixaCritica} role="alert">
            <TriangleAlert size={18} aria-hidden="true" />
            <div>
              <h2 className={styles.h2}>Não foi possível avaliar</h2>
              <p className={styles.muted}>{fase.mensagem}</p>
              <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={v.tentarDeNovo}>
                <RefreshCw size={13} aria-hidden="true" />
                Tentar de novo
              </button>
            </div>
          </div>
        )}

        {fase.tipo === 'resultado' && <Detalhes avaliacao={fase.avaliacao} v={v} />}

        {fase.tipo === 'nenhum' && !buscando && (
          <div className={styles.nota}>
            <CircleHelp size={14} aria-hidden="true" />
            <div>Escolha um jogo para comparar com este computador. O catálogo e as tabelas de níveis vêm dentro do app: nada é enviado.</div>
          </div>
        )}
      </div>
    </div>
  )
}

function Detalhes({ avaliacao, v }: { avaliacao: Avaliacao; v: ReturnType<typeof useVaiRodar> }) {
  return (
    <>
      {avaliacao.erro_leitura && (
        <div className={styles.caixaCritica} role="alert">
          <TriangleAlert size={18} aria-hidden="true" />
          <div>
            <h2 className={styles.h2}>Não consegui ler o hardware</h2>
            <p className={styles.muted}>{avaliacao.erro_leitura}</p>
            <div className={styles.acoes}>
              <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={v.tentarDeNovo}>
                <RefreshCw size={13} aria-hidden="true" />
                Tentar de novo
              </button>
              {avaliacao.erro_detalhe && <VerDetalhes texto={avaliacao.erro_detalhe} />}
            </div>
          </div>
        </div>
      )}

      {avaliacao.ajustes && (
        <div className={styles.nota}>
          <SlidersHorizontal size={14} aria-hidden="true" />
          <div>
            <strong>Ajustes que costumam resolver</strong>
            <div>{avaliacao.ajustes} O app não altera as configurações do jogo.</div>
          </div>
        </div>
      )}

      <section className={styles.card} aria-label="Critérios">
        <TabelaCriterios criterios={avaliacao.criterios} />
      </section>

      {avaliacao.erro_leitura && (
        <div className={styles.nota}>
          <CircleHelp size={14} aria-hidden="true" />
          <div>Sem leitura completa não há veredito. Nada é estimado no lugar.</div>
        </div>
      )}
      {avaliacao.o_que_mudaria && (
        <div className={styles.nota}>
          <CircleHelp size={14} aria-hidden="true" />
          <div>{avaliacao.o_que_mudaria}</div>
        </div>
      )}
      {!avaliacao.faixa_fps && !avaliacao.erro_leitura && (
        <div className={styles.nota}>
          <CircleHelp size={14} aria-hidden="true" />
          <div>Sem faixa de FPS: este jogo não está na lista curada com medições próprias.</div>
        </div>
      )}

      {avaliacao.medicao_propria && (
        <div className={styles.nota}>
          <Gauge size={14} aria-hidden="true" />
          <div>
            Você mediu este jogo (RN25):{' '}
            {avaliacao.medicao_propria.erro_pct === null
              ? `média de ${Math.round(avaliacao.medicao_propria.media_fps)} FPS, sem faixa estimada para comparar.`
              : `a estimativa errou ${Math.round(avaliacao.medicao_propria.erro_pct)}%.`}{' '}
            Veja em Benchmark de FPS.
          </div>
        </div>
      )}

      {avaliacao.placa_informada && (
        <div className={styles.nota}>
          <CircleHelp size={14} aria-hidden="true" />
          <div>
            A placa de vídeo foi informada por você, não lida do computador.{' '}
            <button type="button" className={styles.link} onClick={() => v.informarPlaca(null)}>
              Voltar à placa detectada
            </button>
          </div>
        </div>
      )}

      {precisaEscolherPlaca(avaliacao) && !v.escolhendoPlaca && (
        <div className={styles.acoes}>
          <button type="button" className={styles.botao} onClick={() => void v.abrirEscolhaDePlaca()}>
            Escolher a placa na lista
          </button>
          <span className={styles.muted}>Escolha o modelo para concluir o veredito.</span>
        </div>
      )}
      {v.escolhendoPlaca && <EscolherPlaca placas={v.placas} onEscolher={v.informarPlaca} onCancelar={v.fecharEscolhaDePlaca} />}

      <Rodape versao={avaliacao.versao_catalogo} />
    </>
  )
}
