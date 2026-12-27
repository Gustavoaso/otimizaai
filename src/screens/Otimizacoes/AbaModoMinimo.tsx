import type { ReactNode } from 'react'
import { AlertTriangle, Check, CircleX, KeyRound, Layers, Loader, Lock, Power, PowerOff, RefreshCw, RotateCcw, Undo2 } from 'lucide-react'
import type { AcaoAvancado } from '../../hooks/avancado'
import {
  podeMarcar,
  TEXTO_ESTADO_ITEM,
  type AjusteJuntarVisivel,
  type EfeitoAgoraMinimo,
  type GrupoMinimo,
  type ItemMinimo,
  type ItemVisivelMinimo,
  type ListaModoMinimo,
  type PlanoModoMinimo,
  type ResultadoModoMinimo,
} from '../../hooks/modoMinimo'
import type { Carga } from '../../hooks/useOtimizacoes'
import { Centro } from './Centro'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import styles from './Otimizacoes.module.css'

interface Props {
  carga: Carga<ListaModoMinimo>
  marcados: ItemMinimo[]
  juntar: boolean
  plano: PlanoModoMinimo | null
  esperando: AcaoAvancado | null
  resultado: ResultadoModoMinimo | null
  erro: string | null
  /** Outra ação das Otimizações está rodando: a trava é única no backend */
  ocupadoGeral: boolean
  onAlternar: (item: ItemMinimo) => void
  onAlternarJuntar: () => void
  onAplicar: () => void
  onDesfazer: () => void
  onConfirmar: () => void
  onCancelarPlano: () => void
  onRecarregar: () => void
}

const GRUPOS: { grupo: GrupoMinimo; titulo: string; texto: string }[] = [
  { grupo: 'seguro', titulo: 'Seguro', texto: 'Quase ninguém usa. Vem marcado.' },
  { grupo: 'depende_do_uso', titulo: 'Depende do uso', texto: 'Marque só o que você não usa.' },
]

const ESTADO_ACAO: Record<ResultadoModoMinimo['estado'], string> = {
  aplicado: 'aplicado',
  desfeito: 'desfeito',
  parcial: 'em parte',
  negado: 'permissão negada',
  falhou: 'não concluído',
}

function Nota({ tom, icone, children }: { tom: 'ok' | 'critica' | 'info' | 'neutra'; icone: ReactNode; children: ReactNode }) {
  const classe = { ok: styles.notaOk, critica: styles.notaCritica, info: styles.notaInfo, neutra: styles.notaNeutra }[tom]
  return (
    <div className={`${styles.nota} ${classe}`}>
      {icone}
      <span>{children}</span>
    </div>
  )
}

function ChipEstado({ item }: { item: ItemVisivelMinimo }) {
  const texto = TEXTO_ESTADO_ITEM[item.estado]
  if (item.estado === 'desligado') return <Chip tom="neutro" icone={<PowerOff size={12} aria-hidden="true" />}>{texto}</Chip>
  if (item.estado === 'parcial') return <Chip tom="aviso">{texto}</Chip>
  if (item.estado === 'indisponivel') return <Chip tom="neutro" bloqueado>{texto}</Chip>
  return <Chip tom="neutro" icone={<Power size={12} aria-hidden="true" />}>{texto}</Chip>
}

function Linha({ item, marcado, travado, onAlternar }: { item: ItemVisivelMinimo; marcado: boolean; travado: boolean; onAlternar: Props['onAlternar'] }) {
  const marcavel = podeMarcar(item)
  const ligado = marcado && marcavel
  return (
    <div className={`${styles.linha} ${styles.linhaAvancado} ${ligado ? styles.linhaMarcada : ''} ${travado ? styles.linhaTravada : ''}`}>
      <input
        type="checkbox"
        className={styles.caixa}
        aria-label={`Marcar ${item.titulo}`}
        checked={ligado}
        disabled={!marcavel || travado}
        onChange={() => onAlternar(item.item)}
      />
      <div className={styles.textoLinha}>
        <div className={styles.nomeProcesso}>{item.titulo}</div>
        <div className={styles.muted}>{item.descricao}</div>
        <div className={styles.muted}>
          <b>Você perde:</b> {item.perde}
        </div>
        <div className={styles.chips} style={{ marginTop: 7 }}>
          <ChipEstado item={item} />
          {item.reinicio_pendente && (
            <Chip tom="info" icone={<RotateCcw size={12} aria-hidden="true" />}>Vale após reiniciar</Chip>
          )}
        </div>
        {item.erro_leitura && (
          <Nota tom="neutra" icone={<AlertTriangle size={13} aria-hidden="true" />}>
            <b>Sem leitura:</b> {item.erro_leitura}
          </Nota>
        )}
      </div>
    </div>
  )
}

function LinhaJuntar({ ajuste, marcado, travado, onAlternar }: { ajuste: AjusteJuntarVisivel; marcado: boolean; travado: boolean; onAlternar: () => void }) {
  return (
    <div className={`${styles.linha} ${styles.linhaAvancado} ${marcado ? styles.linhaMarcada : ''} ${travado ? styles.linhaTravada : ''}`}>
      <input
        type="checkbox"
        className={styles.caixa}
        aria-label={`Marcar ${ajuste.titulo} (SvcHostSplitDisable)`}
        checked={marcado}
        disabled={travado}
        onChange={onAlternar}
      />
      <div className={styles.textoLinha}>
        <div className={styles.nomeProcesso}>
          {ajuste.titulo} <span className={`${styles.mono} ${styles.muted}`}>(SvcHostSplitDisable)</span>
        </div>
        <div className={styles.muted}>{ajuste.descricao}</div>
        <div className={styles.muted}>
          <b>Você perde:</b> {ajuste.perde}
        </div>
        <div className={styles.chips} style={{ marginTop: 7 }}>
          {ajuste.servicos_juntos.length > 0 ? (
            <Chip tom="neutro" icone={<Layers size={12} aria-hidden="true" />}>
              Já junto em {ajuste.servicos_juntos.length} {ajuste.servicos_juntos.length === 1 ? 'serviço' : 'serviços'}
            </Chip>
          ) : (
            <Chip tom="neutro">Separado</Chip>
          )}
          {ajuste.reinicio_pendente && (
            <Chip tom="info" icone={<RotateCcw size={12} aria-hidden="true" />}>Vale após reiniciar</Chip>
          )}
        </div>
      </div>
    </div>
  )
}

const TEXTO_EFEITO: Record<EfeitoAgoraMinimo, string> = {
  parado_agora: 'parado agora',
  ja_parado: 'já estava parado',
  vale_apos_reiniciar: 'desligado; vale após reiniciar',
  reiniciado: 'iniciado de volta agora',
  nao_reiniciado: 'restaurado; não iniciou agora',
  sem_inicio: 'restaurado; não rodava antes',
}

/** Resultado por item (D-085): o que aconteceu com os serviços e, se não parou/iniciou, o motivo */
function ListaEfeitos({ resultado, lista }: { resultado: ResultadoModoMinimo; lista: ListaModoMinimo }) {
  const comEfeito = resultado.itens.filter(i => i.efeito)
  if (comEfeito.length === 0 && resultado.juntar !== 'aplicado') return null
  return (
    <ul className={styles.itensPainel}>
      {comEfeito.map(i => (
        <li key={i.item}>
          {lista.itens.find(x => x.item === i.item)?.titulo ?? i.item}: {i.efeito ? TEXTO_EFEITO[i.efeito] : ''}
          {i.motivo && <div className={styles.muted}>{i.motivo}</div>}
        </li>
      ))}
      {resultado.juntar === 'aplicado' && <li>{lista.juntar?.titulo ?? 'Juntar serviços'}: só vale após reiniciar o Windows</li>}
    </ul>
  )
}

/** O que aconteceu na última ação: só diz "aplicado" (ou "desfeito") quando o backend confirmou */
function NotaResultado({ resultado, lista }: { resultado: ResultadoModoMinimo; lista: ListaModoMinimo }) {
  if (resultado.estado === 'aplicado') {
    return (
      <Nota tom="ok" icone={<Check size={13} aria-hidden="true" />}>
        <b>Aplicado.</b> {resultado.vale_apos_reiniciar ? 'Parte só vale após reiniciar o Windows.' : 'Nada pendente de reinício.'} Valor anterior guardado.
        <ListaEfeitos resultado={resultado} lista={lista} />
      </Nota>
    )
  }
  if (resultado.estado === 'desfeito') {
    return (
      <Nota tom="ok" icone={<Check size={13} aria-hidden="true" />}>
        <b>Desfeito.</b> O valor anterior voltou.
        <ListaEfeitos resultado={resultado} lista={lista} />
      </Nota>
    )
  }
  if (resultado.estado === 'negado') {
    return (
      <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
        <b>{resultado.motivo ?? 'Permissão negada. Nada foi alterado.'}</b>
      </Nota>
    )
  }
  if (resultado.estado === 'falhou') {
    return (
      <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
        <b>Não foi possível concluir.</b> {resultado.motivo ?? ''}
      </Nota>
    )
  }
  const titulo = (item: ItemMinimo) => lista.itens.find(i => i.item === item)?.titulo ?? item
  return (
    <Nota tom="critica" icone={<AlertTriangle size={13} aria-hidden="true" />}>
      <b>Concluído só em parte.</b> {resultado.motivo ?? ''}
      <ul className={styles.itensPainel}>
        {resultado.itens.map(i => (
          <li key={i.item}>
            {titulo(i.item)}: {ESTADO_ACAO[i.estado]}
            {i.efeito && ` (${TEXTO_EFEITO[i.efeito]})`}
          </li>
        ))}
        {resultado.juntar && <li>{lista.juntar?.titulo ?? 'Juntar serviços'}: {ESTADO_ACAO[resultado.juntar]}</li>}
      </ul>
    </Nota>
  )
}

function ConteudoPlano({ plano }: { plano: PlanoModoMinimo }) {
  const aplicar = plano.acao === 'aplicar'
  return (
    <>
      <p className={styles.muted}>{aplicar ? 'Será desligado:' : 'Volta ao valor anterior:'}</p>
      <ul className={styles.itensPainel}>
        {plano.itens.map(i => (
          <li key={i.item}>
            <div>
              <b>{i.titulo}</b> <span className={`${styles.mono} ${styles.muted}`}>{i.servicos.join(', ')}</span>
              {i.perde && <div className={styles.muted}>Você perde: {i.perde}</div>}
              {i.mexe_agora.length > 0 && (
                <div className={styles.muted}>
                  {aplicar ? 'Será parado agora:' : 'Volta a iniciar agora:'} {i.mexe_agora.join(', ')}
                </div>
              )}
            </div>
          </li>
        ))}
        {plano.juntar && (
          <li>
            <div>
              <b>{plano.juntar.titulo}</b> <span className={`${styles.mono} ${styles.muted}`}>{plano.juntar.servicos.join(', ')}</span>
              {plano.juntar.perde && <div className={styles.muted}>Você perde: {plano.juntar.perde}</div>}
            </div>
          </li>
        )}
      </ul>
      <p className={styles.muted}>
        {aplicar
          ? 'Os serviços em execução são parados agora, sem reiniciar; os que o Windows não deixar parar ficam desligados e valem após reiniciar. '
          : 'Os serviços que rodavam antes voltam a iniciar agora. '}
        {plano.juntar ? 'O ajuste de juntar serviços só vale após reiniciar o Windows. ' : ''}
        O Windows vai pedir permissão de administrador (UAC). {aplicar ? 'O valor atual fica guardado e dá para desfazer.' : ''}
      </p>
    </>
  )
}

export function AbaModoMinimo(p: Props) {
  const { carga, marcados, juntar, plano, esperando, resultado, erro, ocupadoGeral } = p
  if (carga.tipo === 'carregando') {
    return (
      <Centro papel="status" icone={<Layers size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo o Modo mínimo…" texto="O app só lê o registro. Nada é alterado.">
        <BarraIndeterminada />
      </Centro>
    )
  }
  if (carga.tipo === 'erro') {
    return (
      <Centro papel="alert" icone={<AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Não consegui ler o Modo mínimo" texto={carga.mensagem}>
        <button type="button" className={styles.botao} onClick={p.onRecarregar}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </Centro>
    )
  }

  const lista = carga.dados
  if (!lista.disponivel) {
    return (
      <div className={styles.rolagem}>
        <Centro icone={<Lock size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Modo mínimo indisponível neste sistema" texto={lista.motivo ?? 'Disponível só no Windows.'} />
      </div>
    )
  }

  const aguardandoBackend = lista.fase.tipo === 'aguardando_permissao'
  const travado = ocupadoGeral || esperando !== null || aguardandoBackend
  const nadaMarcado = !juntar && !lista.itens.some(i => marcados.includes(i.item) && podeMarcar(i))

  return (
    <div className={styles.rolagem}>
      {erro && (
        <p role="alert" className={`${styles.avisoCritico} ${styles.muted}`}>
          {erro}
        </p>
      )}

      <section aria-labelledby="modo-minimo-titulo">
        <div className={styles.lista}>
          <div style={{ padding: '14px 16px 4px' }}>
            <div className={styles.cabecalhoCard}>
              <Layers size={16} aria-hidden="true" />
              <h2 id="modo-minimo-titulo" className={styles.h2}>Modo mínimo</h2>
              <span style={{ marginLeft: 'auto' }}>
                <Chip tom="info" icone={<KeyRound size={13} aria-hidden="true" />}>Administrador</Chip>
              </span>
            </div>
            <p className={styles.muted} style={{ marginTop: 4 }}>
              Desliga serviços do Windows que você não usa. Muda como o serviço inicia e para o que está rodando agora; o que não parar vale após reiniciar. O Windows vai pedir permissão de administrador (UAC). Só Windows.
            </p>
          </div>

          {GRUPOS.map(g => {
            const itens = lista.itens.filter(i => i.grupo === g.grupo)
            if (itens.length === 0) return null
            return (
              <div key={g.grupo} role="group" aria-label={g.titulo}>
                <div style={{ padding: '12px 16px 4px', borderTop: '1px solid var(--divider)' }}>
                  <div className={styles.grupoRotulo}>{g.titulo}</div>
                  <div className={styles.muted}>{g.texto}</div>
                </div>
                {itens.map(item => (
                  <Linha key={item.item} item={item} marcado={marcados.includes(item.item)} travado={travado} onAlternar={p.onAlternar} />
                ))}
              </div>
            )
          })}

          {lista.juntar && (
            <div role="group" aria-label="Ajuste">
              <div style={{ padding: '12px 16px 4px', borderTop: '1px solid var(--divider)' }}>
                <div className={styles.grupoRotulo}>Ajuste</div>
                <div className={styles.muted}>Vem desmarcado.</div>
              </div>
              <LinhaJuntar ajuste={lista.juntar} marcado={juntar} travado={travado} onAlternar={p.onAlternarJuntar} />
            </div>
          )}

          <div style={{ padding: '12px 16px 14px', borderTop: '1px solid var(--divider)' }}>
            {(esperando !== null || aguardandoBackend) && (
              <div role="status">
                <Nota tom="info" icone={<Loader size={13} className={styles.girar} aria-hidden="true" />}>
                  O Windows pediu permissão de administrador. Confirme para continuar.
                </Nota>
              </div>
            )}
            {resultado && esperando === null && (
              <div role="status">
                <NotaResultado resultado={resultado} lista={lista} />
              </div>
            )}
            {!resultado && lista.reinicio_pendente && esperando === null && (
              <Nota tom="info" icone={<RotateCcw size={13} aria-hidden="true" />}>
                Há mudança do Modo mínimo esperando o Windows reiniciar.
              </Nota>
            )}
            <div className={styles.chips} style={{ marginTop: 10, alignItems: 'center' }}>
              <button type="button" className={`${styles.botao} ${styles.primario}`} disabled={travado || nadaMarcado} onClick={p.onAplicar}>
                Aplicar…
              </button>
              {lista.ha_item_aplicado && (
                <button type="button" className={styles.botao} disabled={travado} onClick={p.onDesfazer}>
                  <Undo2 size={14} aria-hidden="true" />
                  Desfazer…
                </button>
              )}
              <span className={styles.muted}>O app não promete um número de processos a menos.</span>
            </div>
          </div>
        </div>
      </section>

      {plano && (
        <Confirmacao
          titulo={plano.acao === 'aplicar' ? 'Aplicar o Modo mínimo?' : 'Desfazer o Modo mínimo?'}
          rotuloConfirmar={plano.acao === 'aplicar' ? 'Aplicar' : 'Desfazer'}
          destrutiva
          onCancelar={p.onCancelarPlano}
          onConfirmar={p.onConfirmar}
        >
          <ConteudoPlano plano={plano} />
        </Confirmacao>
      )}
    </div>
  )
}
