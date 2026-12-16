import { Ban, CircleHelp, Gauge, Play, RefreshCw, ShieldAlert, TriangleAlert } from 'lucide-react'
import { dataCurta, fps, podeMedir, type JogoBenchmark } from '../../hooks/benchmark'
import { usePlataforma } from '../../hooks/usePlataforma'
import { useBenchmark } from '../../hooks/useBenchmark'
import { Capa } from '../VaiRodar/Capa'
import { ErroInterrompida, ErroPresentMon, Indisponivel } from './Avisos'
import { AntesSalvo, Medindo, Preparar } from './Guia'
import { PrecisaoDaEstimativa } from './Precisao'
import { ResultadoAntesDepois } from './Resultado'
import base from '../VaiRodar/VaiRodar.module.css'
import styles from './Benchmark.module.css'

interface Props {
  /** Troca de tela (ex.: "otimizacoes", "vai-rodar"); a navegação mora no App */
  onNavegar?: (id: string) => void
}

function LinhaJogo({ jogo, medirLiberado, onMedir, onVerResultado }: { jogo: JogoBenchmark; medirLiberado: boolean; onMedir: (j: JogoBenchmark) => void; onVerResultado: (j: JogoBenchmark) => void }) {
  const liberado = podeMedir(jogo)
  return (
    <li className={`${styles.linhaJogo} ${liberado ? '' : styles.desligado}`}>
      <Capa key={jogo.id} jogo={{ id: jogo.id, nome: jogo.nome, steam_app_id: jogo.steam_app_id, genero: jogo.genero, ano: jogo.ano }} />
      <div className={styles.textoJogo}>
        <span className={base.gn}>{jogo.nome}</span>
        {liberado ? (
          <span className={base.muted}>
            {jogo.ultima ? `Última medição: ${dataCurta(jogo.ultima.criado_em)} · média ${fps(jogo.ultima.media_fps)} FPS` : 'Sem medição ainda'}
            {jogo.em_execucao && ' · jogo aberto agora'}
          </span>
        ) : (
          <span className={base.muted}>Motivo: {jogo.bloqueio_anticheat}</span>
        )}
      </div>
      <span className={styles.lojaChip}>{jogo.loja}</span>
      {liberado ? (
        <>
          {jogo.ultima && (
            <button type="button" className={`${base.botao} ${base.pequeno}`} onClick={() => onVerResultado(jogo)} aria-label={`Ver resultado de ${jogo.nome}`}>
              Resultado
            </button>
          )}
          <button type="button" className={`${base.botao} ${base.pequeno}`} disabled={!medirLiberado} onClick={() => onMedir(jogo)} aria-label={`Medir ${jogo.nome}`}>
            <Play size={13} aria-hidden="true" />
            Medir
          </button>
        </>
      ) : (
        <button type="button" className={`${base.botao} ${base.pequeno} ${styles.botaoDesligado}`} disabled aria-label={`Teste desligado para ${jogo.nome}`}>
          <Ban size={13} aria-hidden="true" />
          Teste desligado
        </button>
      )}
    </li>
  )
}

export function Benchmark({ onNavegar }: Props) {
  const plataforma = usePlataforma()
  const b = useBenchmark(plataforma === 'windows')

  if (plataforma === null) {
    return (
      <div className={base.pagina}>
        <div className={base.rolagem}>
          <p role="status" className={base.muted}>Carregando…</p>
        </div>
      </div>
    )
  }
  if (plataforma !== 'windows') {
    return (
      <div className={base.pagina}>
        <div className={base.rolagem}>
          <section className={base.card}>
            <Indisponivel plataforma={plataforma} onNavegar={onNavegar} />
          </section>
        </div>
      </div>
    )
  }

  const { tela } = b
  const presentmonOk = b.presentmon?.situacao === 'ok'
  const semMedicao = b.jogos.every(j => !j.ultima)
  const primeiroMedivel = b.jogos.find(podeMedir)

  return (
    <div className={base.pagina}>
      <div className={base.rolagem}>
        <p className={base.muted}>
          Meça o FPS do seu jogo antes e depois das otimizações. O app lê só os tempos de cada quadro (PresentMon): não toca no jogo nem captura imagem.
        </p>

        {tela.tipo === 'carregando' && <p role="status" className={base.muted}>Procurando jogos neste PC…</p>}

        {b.presentmon && b.presentmon.situacao !== 'ok' && tela.tipo === 'lista' && <ErroPresentMon situacao={b.presentmon.situacao} onVerificar={() => void b.recarregar()} />}

        {tela.tipo === 'guia' && <Preparar jogo={tela.jogo} momento={tela.momento} erro={tela.erro} iniciando={b.iniciando} onIniciar={() => void b.iniciar(tela.jogo, tela.momento)} onCancelar={b.voltar} />}
        {tela.tipo === 'medindo' && <Medindo tela={tela} onParar={() => void b.cancelar()} />}
        {tela.tipo === 'salvo' && <AntesSalvo medicao={tela.medicao} onOtimizacoes={() => onNavegar?.('otimizacoes')} onMedirDepois={() => b.abrirGuia(tela.jogo, 'depois')} />}
        {tela.tipo === 'interrompida' && (
          <>
            <ErroInterrompida aosS={tela.aos_s} motivo={tela.motivo} onRepetir={() => b.abrirGuia(tela.jogo, tela.momento)} />
            <div className={base.acoes}>
              <button type="button" className={base.botao} onClick={b.voltar}>Voltar à lista</button>
            </div>
          </>
        )}
        {tela.tipo === 'resultado' && tela.par.depois && (
          <>
            <ResultadoAntesDepois jogo={tela.jogo} antes={tela.par.antes} depois={tela.par.depois} onMedirDeNovo={() => b.abrirGuia(tela.jogo, 'antes')} onOtimizacoes={() => onNavegar?.('otimizacoes')} />
            <div className={base.acoes}>
              <button type="button" className={base.botao} onClick={b.voltar}>Voltar à lista</button>
            </div>
          </>
        )}

        {tela.tipo === 'lista' && (
          <>
            {b.erroLista && (
              <div className={base.caixaCritica} role="alert">
                <TriangleAlert size={18} aria-hidden="true" />
                <div>
                  <h2 className={base.h2}>Não foi possível ler os jogos</h2>
                  <p className={base.muted}>{b.erroLista}</p>
                  <button type="button" className={`${base.botao} ${base.pequeno}`} onClick={() => void b.recarregar()}>
                    <RefreshCw size={13} aria-hidden="true" />
                    Tentar de novo
                  </button>
                </div>
              </div>
            )}

            {!b.erroLista && semMedicao && (
              <section className={base.card} aria-label="Sem medição ainda">
                <div className={base.vazio}>
                  <span className={base.anel}>
                    <Gauge size={22} aria-hidden="true" />
                  </span>
                  <h2 className={base.h2}>Ainda sem medição de FPS</h2>
                  <p className={base.muted}>Meça antes de otimizar para ver o ganho real nos seus jogos. Leva cerca de 2 minutos por jogo.</p>
                  <button
                    type="button"
                    className={`${base.botao} ${styles.botaoPrimario}`}
                    disabled={!primeiroMedivel || !presentmonOk}
                    onClick={() => primeiroMedivel && b.abrirGuia(primeiroMedivel, 'antes')}
                  >
                    Começar medição guiada
                  </button>
                  {!primeiroMedivel && <p className={base.muted}>Nenhum jogo medível foi detectado neste PC.</p>}
                </div>
                <div className={base.nota}>
                  <CircleHelp size={14} aria-hidden="true" />
                  <div>
                    Para jogos que você ainda não instalou, use o{' '}
                    <button type="button" className={base.link} onClick={() => onNavegar?.('vai-rodar')}>
                      Vai rodar?
                    </button>
                    .
                  </div>
                </div>
              </section>
            )}

            {!b.erroLista && (
              <section className={base.card} aria-label="Jogos neste PC">
                <div className={styles.cabecalhoLista}>
                  <div className={base.eyebrow}>Jogos neste PC</div>
                  <span className={base.muted}>
                    {b.jogos.length} {b.jogos.length === 1 ? 'detectado' : 'detectados'}
                  </span>
                </div>
                {b.jogos.length === 0 ? (
                  <p className={base.muted}>Nenhum jogo do catálogo foi detectado na Steam deste PC. A Epic ainda não é lida.</p>
                ) : (
                  <ul className={base.lista}>
                    {b.jogos.map(j => (
                      <LinhaJogo key={j.id} jogo={j} medirLiberado={presentmonOk} onMedir={jogo => b.abrirGuia(jogo, 'antes')} onVerResultado={jogo => void b.verResultado(jogo)} />
                    ))}
                  </ul>
                )}
                <div className={base.nota}>
                  <ShieldAlert size={14} aria-hidden="true" />
                  <div>Jogos com anticheat ficam com o teste desligado até serem testados.</div>
                </div>
              </section>
            )}

            {!b.erroLista && b.precisao && <PrecisaoDaEstimativa precisao={b.precisao} />}
          </>
        )}
      </div>
    </div>
  )
}
