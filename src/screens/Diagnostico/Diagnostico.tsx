import { useState } from 'react'
import { CircleCheck, Clock, Hourglass, Info, OctagonAlert, PauseCircle, TriangleAlert } from 'lucide-react'
import { useDiagnostico } from '../../hooks/useDiagnostico'
import {
  contarPorGravidade,
  textoDuracao,
  textoJanela,
  ROTULO_GRAVIDADE,
  type Gravidade,
  type ResultadoDiagnostico,
} from '../../hooks/diagnostico'
import {
  CPU_ALTA_PCT,
  DISCO_CHEIO_PCT,
  JANELA_24H_SEGUNDOS,
  JANELA_PADRAO_SEGUNDOS,
  PICO_CPU_DIFERENCA_PCT,
  PICO_CPU_MEDIA_MINIMA_PCT,
  RAM_ALTA_PCT,
  RAM_SUBINDO_GANHO_PCT,
  RAM_SUBINDO_HORAS_MINIMAS,
  SWAP_ALTA_PCT,
} from '../../hooks/diagnostico-limiares'
import { CartaoAchado, CLASSE } from './CartaoAchado'
import { GraficoHoras } from './GraficoHoras'
import styles from './Diagnostico.module.css'

const JANELAS = [JANELA_PADRAO_SEGUNDOS, 3600, JANELA_24H_SEGUNDOS]
const ICONE: Record<Gravidade, React.ReactNode> = {
  critico: <OctagonAlert size={16} strokeWidth={2} aria-hidden="true" />,
  atencao: <TriangleAlert size={16} strokeWidth={2} aria-hidden="true" />,
  info: <Info size={16} strokeWidth={2} aria-hidden="true" />,
}

const hora = (data: Date) => data.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', hour12: false })

function Contadores({ resultado }: { resultado: ResultadoDiagnostico | null }) {
  const total = resultado ? contarPorGravidade(resultado.achados) : null
  return (
    <ul className={styles.contadores} aria-label="Resumo dos achados">
      {(['critico', 'atencao', 'info'] as const).map((g) => (
        <li key={g} className={`${styles.contador} ${CLASSE[g]}`}>
          {ICONE[g]}
          <span className={styles.numero}>{total ? total[g] : '—'}</span>
          <span>{ROTULO_GRAVIDADE[g]}</span>
        </li>
      ))}
    </ul>
  )
}

function SeletorJanela({ janela, onEscolher }: { janela: number; onEscolher: (s: number) => void }) {
  return (
    <div className={styles.seletorLinha}>
      <div className={styles.seletor} role="group" aria-label="Janela de análise">
        {JANELAS.map((s) => (
          <button key={s} type="button" className={`${styles.opcao} ${s === janela ? styles.opcaoAtiva : ''}`} aria-pressed={s === janela} onClick={() => onEscolher(s)}>
            {textoJanela(s)}
          </button>
        ))}
      </div>
    </div>
  )
}

function Painel({ icone, titulo, children }: { icone: React.ReactNode; titulo: string; children: React.ReactNode }) {
  return (
    <section className={`${styles.card} ${styles.centro}`}>
      {icone}
      <h2 className={styles.h2}>{titulo}</h2>
      {children}
    </section>
  )
}

function Coletando({ resultado, janela, onEscolher }: { resultado: ResultadoDiagnostico; janela: number; onEscolher: (s: number) => void }) {
  const { cobertoSegundos, necessarioSegundos, horas } = resultado.insuficiente!
  const pct = Math.min(100, Math.round((cobertoSegundos / necessarioSegundos) * 100))
  return (
    <Painel icone={<Hourglass size={36} strokeWidth={1.75} aria-hidden="true" />} titulo="Coletando dados">
      {horas ? (
        <p className={styles.muted}>
          Para analisar {textoJanela(janela)}, o app precisa de pelo menos {horas.necessarias} horas completas de dados. Há {horas.completas}; faltam {horas.necessarias - horas.completas}.
          Hora incompleta não conta. Sem isso o app prefere não palpitar sobre tendências de CPU e RAM.
        </p>
      ) : (
        <p className={styles.muted}>
          Para analisar {textoJanela(janela)}, o app precisa de amostras cobrindo pelo menos {textoDuracao(necessarioSegundos)}. Há {textoDuracao(cobertoSegundos)}; faltam{' '}
          {textoDuracao(necessarioSegundos - cobertoSegundos)}. Sem isso o app prefere não palpitar sobre RAM, CPU e temperatura.
        </p>
      )}
      <div className={styles.progresso} role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100} aria-label={`Amostras coletadas para a janela de ${textoJanela(janela)}`}>
        <div className={styles.progressoPreenchido} style={{ width: `${pct}%` }} />
      </div>
      {janela !== JANELA_PADRAO_SEGUNDOS && (
        <button type="button" className={styles.botao} onClick={() => onEscolher(JANELA_PADRAO_SEGUNDOS)}>
          <Clock size={14} aria-hidden="true" />
          Ver janela de {textoJanela(JANELA_PADRAO_SEGUNDOS)}
        </button>
      )}
      <p className={styles.muted}>A leitura do disco já vale agora e não espera a janela.</p>
    </Painel>
  )
}

function TudoCerto({ resultado, janela }: { resultado: ResultadoDiagnostico; janela: number }) {
  // Sem sensor, a temperatura não foi verificada
  const semSensor = resultado.achados.some((a) => a.id === 'sem-sensor-temperatura')
  const verificados =
    janela === JANELA_24H_SEGUNDOS
      ? 'tendência de CPU por hora do dia, tendência de RAM, disco e a coleta'
      : semSensor
        ? 'RAM, CPU, disco e a coleta'
        : 'RAM, CPU, temperatura, disco e a coleta'
  return (
    <Painel icone={<CircleCheck size={36} strokeWidth={1.75} className={styles.corOk} aria-hidden="true" />} titulo="Tudo certo">
      <p className={styles.mono}>Nenhum achado Crítico ou de Atenção nos últimos {textoJanela(janela)}</p>
      {resultado.maiores.length > 0 && (
        <p className={styles.muted}>Verificados: {verificados}. Maiores valores da janela: {resultado.maiores.join(', ')}.</p>
      )}
    </Painel>
  )
}

export function Diagnostico({ onNavegar }: { onNavegar: (id: string) => void }) {
  const [janela, setJanela] = useState(JANELA_PADRAO_SEGUNDOS)
  // Só o que o usuário mexeu; o resto segue o padrão (o mais grave aberto)
  const [alternados, setAlternados] = useState<Record<string, boolean>>({})
  const diagnostico = useDiagnostico(janela)

  const resultado = diagnostico.estado === 'pronto' ? diagnostico.resultado : null
  const achados = resultado?.achados ?? []
  const horas = diagnostico.estado === 'pronto' ? diagnostico.horas : null
  const semAlerta = resultado !== null && !resultado.coletaParada && !resultado.insuficiente && !achados.some((a) => a.gravidade !== 'info')

  return (
    <div className={styles.pagina}>
      <div className={styles.rolagem}>
        <section className={styles.card} aria-label="Resumo do diagnóstico">
          <div className={styles.topo}>
            <Contadores resultado={resultado} />
            <span className={styles.muted}>
              {diagnostico.estado === 'pronto' ? `Análise às ${hora(diagnostico.analisadoEm)} · atualiza a cada minuto` : 'Sem análise ainda'}
            </span>
          </div>
          <SeletorJanela janela={janela} onEscolher={setJanela} />
        </section>

        <div className={styles.conteudo}>
          <div className={styles.principal}>
            {diagnostico.estado === 'carregando' && (
              <p role="status" className={styles.muted}>
                Carregando…
              </p>
            )}
            {diagnostico.estado === 'indisponivel' && (
              <Painel icone={<TriangleAlert size={36} strokeWidth={1.75} aria-hidden="true" />} titulo="Diagnóstico indisponível">
                <p className={styles.muted}>Não foi possível ler o histórico agora. Tente de novo em instantes; se persistir, feche e abra o OtimizaAí.</p>
              </Painel>
            )}

            {resultado?.insuficiente && <Coletando resultado={resultado} janela={janela} onEscolher={setJanela} />}
            {semAlerta && resultado && <TudoCerto resultado={resultado} janela={janela} />}

            {achados.length > 0 && (
              <ul className={styles.feed} aria-label="Achados">
                {achados.map((achado, i) => (
                  <CartaoAchado
                    key={achado.id}
                    achado={achado}
                    aberto={alternados[achado.id] ?? i === 0}
                    onAlternar={() => setAlternados((a) => ({ ...a, [achado.id]: !(a[achado.id] ?? i === 0) }))}
                    onNavegar={onNavegar}
                  />
                ))}
              </ul>
            )}

            {resultado?.coletaParada && (
              <Painel icone={<PauseCircle size={36} strokeWidth={1.75} aria-hidden="true" />} titulo="Demais achados pausados">
                <p className={styles.muted}>Sem amostras novas, qualquer conclusão seria sobre dado velho. Os achados anteriores não são mostrados.</p>
              </Painel>
            )}
          </div>
          {diagnostico.estado === 'pronto' && !resultado?.coletaParada && (
            <aside className={styles.lateral} aria-label="Últimas 24 horas">
              <GraficoHoras titulo="CPU" horas={horas?.cpuUso ?? null} />
              <GraficoHoras titulo="RAM" horas={horas?.ramUso ?? null} />
            </aside>
          )}
        </div>

        <p className={styles.premissa}>
          <Info size={16} aria-hidden="true" />
          <span>
            Os limiares são <strong>premissas</strong> (CPU {CPU_ALTA_PCT}%, RAM {RAM_ALTA_PCT}%, swap {SWAP_ALTA_PCT}%, disco {DISCO_CHEIO_PCT}%; em 24 h, pico de CPU de {PICO_CPU_MEDIA_MINIMA_PCT}% ou mais e {PICO_CPU_DIFERENCA_PCT} pontos acima das outras horas, RAM subindo {RAM_SUBINDO_HORAS_MINIMAS} horas seguidas com ganho de {RAM_SUBINDO_GANHO_PCT} pontos; temperatura e limites Críticos seguem os de
            Configurações) e podem não servir para o seu equipamento.{' '}
            <button type="button" className={styles.link} onClick={() => onNavegar('configuracoes')}>
              Ajustar em Configurações · Limiares de alerta
            </button>
          </span>
        </p>
      </div>
    </div>
  )
}
