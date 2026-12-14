import { useState } from 'react'
import { AlertTriangle, Check, History, Lock, MemoryStick, RefreshCw, RotateCcw, X } from 'lucide-react'
import { useLiberarRam } from '../../hooks/useLiberarRam'
import type { Carga } from '../../hooks/useOtimizacoes'
import {
  TEXTO_PROTECAO,
  agruparResultados,
  chaveGrupo,
  formatarDiferenca,
  formatarMb,
  formatarMemoria,
  formatarQuando,
  type DiagnosticoMemoria,
  type EstadoPrograma,
  type Fechamento,
  type FaseRam,
  type GrupoProcesso,
  type ResultadoFechamento,
} from '../../hooks/otimizacoes'
import { Centro } from './Centro'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import styles from './Otimizacoes.module.css'

const TEXTO_ESTADO: Record<EstadoPrograma, string> = {
  fechado: 'Fechado',
  parcial: 'Fechado em parte',
  acesso_negado: 'Não fechou',
  ja_encerrado: 'Já tinha fechado',
  protegido: 'Protegido',
  falhou: 'Não fechou',
}

function Aviso() {
  return (
    <div className={styles.avisoAtencao} role="note">
      <AlertTriangle size={16} aria-hidden="true" />
      <div>
        <strong>Pode perder trabalho não salvo.</strong>
        <div className={styles.muted}>O fechamento é forçado: o programa não pergunta se você quer salvar. Salve o que estiver aberto antes.</div>
      </div>
    </div>
  )
}

function Diagnostico({ carga }: { carga: Carga<DiagnosticoMemoria> }) {
  return (
    <section aria-labelledby="ram-diagnostico">
      <h2 id="ram-diagnostico" className={styles.secao}>Diagnóstico de memória · só leitura</h2>
      {carga.tipo === 'carregando' && <p role="status" className={styles.muted}>Lendo a memória…</p>}
      {carga.tipo === 'erro' && <p role="alert" className={styles.muted}>{carga.mensagem}</p>}
      {carga.tipo === 'pronto' && (
        <div className={styles.diagnostico}>
          <div>
            <div className={styles.eyebrow}>Em uso</div>
            <div className={styles.numeroValor}>{formatarMemoria(carga.dados.em_uso_bytes)} / {formatarMemoria(carga.dados.total_bytes)}</div>
          </div>
          <div>
            <div className={styles.eyebrow}>Em cache (não esvazio)</div>
            <div className={styles.numeroValor}>{carga.dados.cache_bytes === null ? 'Indisponível' : formatarMemoria(carga.dados.cache_bytes)}</div>
          </div>
          <div>
            <div className={styles.eyebrow}>Livre agora</div>
            <div className={styles.numeroValor}>{formatarMemoria(carga.dados.livre_bytes)}</div>
          </div>
          <p className={styles.muted} style={{ gridColumn: '1 / -1' }}>
            Maiores consumidores: {carga.dados.maiores.map(m => m.nome_exibicao).join(', ') || 'nenhum'}
          </p>
        </div>
      )}
    </section>
  )
}

function Historico({ carga, onFechar }: { carga: Carga<Fechamento[]>; onFechar: () => void }) {
  return (
    <section aria-labelledby="ram-historico">
      <h2 id="ram-historico" className={styles.secao}>Histórico de fechamentos · 30 dias</h2>
      {carga.tipo === 'carregando' && <p role="status" className={styles.muted}>Lendo o histórico…</p>}
      {carga.tipo === 'erro' && <p role="alert" className={styles.muted}>{carga.mensagem}</p>}
      {carga.tipo === 'pronto' && carga.dados.length === 0 && <p className={styles.muted}>Nenhum fechamento nos últimos 30 dias.</p>}
      {carga.tipo === 'pronto' && carga.dados.length > 0 && (
        <div className={styles.lista}>
          {carga.dados.map(f => (
            <div key={f.id} className={styles.registroTopo}>
              <div className={styles.textoLinha}>
                <div className={styles.nomeProcesso}>{formatarQuando(f.criado_em)}</div>
                <div className={styles.muted}>
                  {f.itens.filter(i => i.resultado === 'fechado').length} de {f.itens.length} processos fechados
                </div>
              </div>
              <span className={`${styles.mono} ${styles.muted}`}>
                {formatarMemoria(f.livre_antes)} para {f.livre_depois === null ? 'sem medida' : formatarMemoria(f.livre_depois)}
              </span>
            </div>
          ))}
        </div>
      )}
      <button type="button" className={styles.botao} style={{ marginTop: 10 }} onClick={onFechar}>Ocultar histórico</button>
    </section>
  )
}

function Medindo({ antes, fase, total }: { antes: number; fase: FaseRam; total: number }) {
  const itens = [
    { id: 'fechando', texto: fase.fase === 'fechando' ? `Fechando ${total} programas · ${fase.enviados} de ${fase.total} enviados` : `Fechando ${total} programas` },
    { id: 'esperando', texto: fase.fase === 'esperando' ? `Esperando 3 s para o sistema assentar · ${fase.restantes_s} s restantes` : 'Esperando 3 s para o sistema assentar' },
    { id: 'medindo', texto: 'Medindo a RAM livre depois' },
  ]
  const ordem = ['fechando', 'esperando', 'medindo']
  const atual = ordem.indexOf(fase.fase === 'ocioso' ? 'fechando' : fase.fase)
  return (
    <Centro papel="status" icone={<MemoryStick size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Medindo · não feche esta janela" texto={`RAM livre medida antes: ${formatarMemoria(antes)}`}>
      <ol className={styles.fases}>
        {itens.map((i, n) => (
          <li key={i.id} className={n === atual ? styles.faseAtual : undefined} aria-current={n === atual ? 'step' : undefined}>
            {n < atual ? <Check size={14} aria-hidden="true" /> : <span style={{ width: 14 }} aria-hidden="true">{n === atual ? '…' : ''}</span>}
            {i.texto}
          </li>
        ))}
      </ol>
      <p className={styles.muted}>
        <Lock size={12} aria-hidden="true" /> Cancelar indisponível. Depois que o programa foi fechado, não dá para cancelar. O valor final é o medido, sem estimativa.
      </p>
    </Centro>
  )
}

function Resultado({ r, reabertos, onReabrir, onConcluir, onHistorico }: {
  r: ResultadoFechamento
  reabertos: ReadonlyMap<number, string>
  onReabrir: (id: number) => void
  onConcluir: () => void
  onHistorico: () => void
}) {
  const programas = agruparResultados(r.itens)
  const fechados = programas.filter(p => p.fechados > 0).length
  return (
    <div className={styles.rolagem}>
      <div className={styles.cabecalho}>
        <h2 className={styles.h2}>Concluído · {fechados} de {programas.length} {programas.length === 1 ? 'programa fechado' : 'programas fechados'}</h2>
        <div className={styles.acoes}>
          <button type="button" className={styles.botao} onClick={onHistorico}>
            <History size={14} aria-hidden="true" />
            Histórico (30 dias)
          </button>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={onConcluir}>Concluir</button>
        </div>
      </div>
      <div className={styles.card}>
        <div className={styles.numeros}>
          <div className={styles.numero}>
            <span className={styles.eyebrow}>RAM livre antes</span>
            <span className={styles.numeroValor}>{formatarMemoria(r.livre_antes)}</span>
          </div>
          <div className={styles.numero}>
            <span className={styles.eyebrow}>RAM livre depois</span>
            <span className={styles.numeroValor}>{r.livre_depois === null ? 'Não medido' : formatarMemoria(r.livre_depois)}</span>
          </div>
          <div className={styles.numero}>
            <span className={styles.eyebrow}>Diferença</span>
            <span className={styles.numeroValor}>{r.livre_depois === null ? '—' : formatarDiferenca(r.livre_antes, r.livre_depois)}</span>
          </div>
        </div>
        <p className={styles.muted} style={{ marginTop: 10 }}>
          {r.livre_depois === null
            ? 'Não consegui medir a RAM livre depois de fechar; o app não estima.'
            : 'Medido 3 s depois de fechar. O sistema pode voltar a usar essa RAM logo em seguida.'}
        </p>
      </div>

      <h2 className={styles.secao}>O que aconteceu</h2>
      <div className={styles.lista}>
        {programas.map(p => {
          const reab = p.reabrirId === null ? undefined : reabertos.get(p.reabrirId)
          return (
            <div key={p.chave} className={styles.linha}>
              <div className={styles.textoLinha}>
                <div className={styles.nomeProcesso}>{p.nome}</div>
                <div className={styles.muted}>
                  {p.processos} {p.processos === 1 ? 'processo' : 'processos'}
                  {p.motivo ? ` · ${p.motivo}` : ''}
                </div>
              </div>
              <span className={`${styles.tamanho}`}>{formatarMb(p.bytes)}</span>
              <Chip tom={p.estado === 'fechado' ? 'ok' : p.estado === 'parcial' || p.estado === 'ja_encerrado' ? 'aviso' : 'critico'}>{TEXTO_ESTADO[p.estado]}</Chip>
              {p.reabrirId !== null && p.fechados > 0 && (
                reab === 'reaberto' ? (
                  <Chip tom="ok">Reaberto</Chip>
                ) : (
                  <button type="button" className={`${styles.botao} ${styles.pequeno}`} disabled={reab === 'reabrindo'} aria-label={`Reabrir ${p.nome}`} onClick={() => onReabrir(p.reabrirId as number)}>
                    <RotateCcw size={12} aria-hidden="true" />
                    {reab === 'reabrindo' ? 'Reabrindo…' : 'Reabrir'}
                  </button>
                )
              )}
              {reab !== undefined && reab !== 'reabrindo' && reab !== 'reaberto' && <span role="alert" className={styles.muted}>{reab}</span>}
            </div>
          )
        })}
      </div>
      <div className={styles.avisoAtencao} style={{ marginTop: 12 }}>
        <AlertTriangle size={16} aria-hidden="true" />
        <div>
          <strong>Reabrir não devolve o trabalho perdido.</strong>
          <div className={styles.muted}>Ele abre o programa de novo, do zero. Abas, rascunhos e arquivos não salvos não voltam.</div>
        </div>
      </div>
    </div>
  )
}

function Item({ g, marcado, onAlternar }: { g: GrupoProcesso; marcado: boolean; onAlternar: () => void }) {
  const protegido = g.protegido !== null
  return (
    <div className={`${styles.linha} ${marcado ? styles.linhaMarcada : ''}`}>
      {protegido ? (
        <Lock size={16} aria-hidden="true" />
      ) : (
        <input type="checkbox" className={styles.caixa} aria-label={`Marcar ${g.nome_exibicao}`} checked={marcado} onChange={onAlternar} />
      )}
      <div className={styles.textoLinha}>
        <div className={styles.nomeProcesso}>{g.nome_exibicao}</div>
        <div className={styles.muted}>
          {g.protegido ? TEXTO_PROTECAO[g.protegido] : `${g.processos} ${g.processos === 1 ? 'processo' : 'processos'}`}
        </div>
      </div>
      <span className={styles.tamanho}>{formatarMb(g.bytes)}</span>
    </div>
  )
}

export function LiberarRam() {
  const r = useLiberarRam()
  const [confirmando, setConfirmando] = useState(false)
  const { estado } = r

  if (estado.tipo === 'carregando') {
    return (
      <Centro papel="status" icone={<MemoryStick size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo os programas abertos…" texto="O app só lê nomes e consumo de memória. Nada é fechado.">
        <div className={styles.progresso} aria-hidden="true"><i /></div>
      </Centro>
    )
  }
  if (estado.tipo === 'erro') {
    return (
      <Centro papel="alert" icone={<AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Não consegui ler os processos" texto={`${estado.mensagem} Nada foi fechado e nada foi alterado.`}>
        <button type="button" className={styles.botao} onClick={r.atualizar}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </Centro>
    )
  }
  if (estado.tipo === 'fechando') {
    const total = estado.lista.grupos.filter(g => r.marcados.has(chaveGrupo(g))).length
    return <Medindo antes={estado.lista.livre_bytes} fase={estado.fase} total={total} />
  }
  if (estado.tipo === 'resultado') {
    return (
      <>
        <Resultado r={estado.resultado} reabertos={r.reabertos} onReabrir={r.reabrir} onConcluir={r.concluir} onHistorico={r.verHistorico} />
        {r.historico && <div className={styles.rolagem}><Historico carga={r.historico} onFechar={r.fecharHistorico} /></div>}
      </>
    )
  }

  const { lista } = estado
  const elegiveis = lista.grupos.filter(g => g.protegido === null)
  const protegidos = lista.grupos.filter(g => g.protegido !== null)
  const escolhidos = elegiveis.filter(g => r.marcados.has(chaveGrupo(g)))
  const bytesEscolhidos = escolhidos.reduce((s, g) => s + g.bytes, 0)

  return (
    <div className={styles.pagina}>
      <div className={styles.rolagem}>
        <div className={styles.cabecalho}>
          <div className={styles.muted}>
            {lista.elegiveis} {lista.elegiveis === 1 ? 'programa elegível' : 'programas elegíveis'} · nada fecha sem o seu OK
          </div>
          <div className={styles.acoes}>
            <button type="button" className={styles.botao} onClick={r.atualizar}>
              <RefreshCw size={14} aria-hidden="true" />
              Atualizar lista
            </button>
            <button type="button" className={styles.botao} onClick={r.verHistorico}>
              <History size={14} aria-hidden="true" />
              Histórico (30 dias)
            </button>
          </div>
        </div>

        <div className={styles.card}>
          <div className={styles.numeros} style={{ gridTemplateColumns: 'repeat(2, 1fr)', marginTop: 0 }}>
            <div className={styles.numero}>
              <span className={styles.eyebrow}>RAM livre antes</span>
              <span className={styles.numeroValor}>{formatarMemoria(lista.livre_bytes)}</span>
            </div>
            <div className={styles.numero}>
              <span className={styles.eyebrow}>RAM livre depois</span>
              <span className={styles.numeroValor}>—</span>
            </div>
          </div>
          <p className={styles.muted} style={{ marginTop: 8 }}>Medido agora. O &quot;depois&quot; é medido 3 s depois de fechar.</p>
        </div>

        {r.erroAcao && <p role="alert" className={`${styles.avisoCritico} ${styles.muted}`} style={{ marginTop: 12 }}>{r.erroAcao}</p>}

        {lista.elegiveis === 0 ? (
          <Centro
            icone={<Check size={24} strokeWidth={1.5} aria-hidden="true" />}
            titulo="Nada para fechar agora"
            texto="O que sobrou aberto é do sistema, antivírus, anticheat ou do próprio OtimizaAí. Esses ficam protegidos e não aparecem para fechar."
          />
        ) : (
          <>
            <h2 className={styles.secao}>Por consumo de RAM</h2>
            <div className={styles.lista}>
              {elegiveis.map(g => (
                <Item key={chaveGrupo(g)} g={g} marcado={r.marcados.has(chaveGrupo(g))} onAlternar={() => r.alternar(chaveGrupo(g))} />
              ))}
            </div>
          </>
        )}

        {protegidos.length > 0 && (
          <>
            <h2 className={styles.secao}>Nunca fecho estes</h2>
            <div className={styles.lista}>
              {protegidos.map(g => (
                <Item key={chaveGrupo(g)} g={g} marcado={false} onAlternar={() => undefined} />
              ))}
            </div>
          </>
        )}

        <div style={{ marginTop: 12 }}><Aviso /></div>

        {r.diagnostico ? (
          <Diagnostico carga={r.diagnostico} />
        ) : (
          <button type="button" className={styles.botao} style={{ marginTop: 12 }} onClick={r.verDiagnostico}>
            <MemoryStick size={14} aria-hidden="true" />
            Ver diagnóstico de memória
          </button>
        )}
        {r.historico && <Historico carga={r.historico} onFechar={r.fecharHistorico} />}
      </div>

      {elegiveis.length > 0 && (
        <div className={styles.barraAcao} role="region" aria-label="Ação do Liberar RAM">
          <span className={styles.muted}>
            <strong>{escolhidos.length} {escolhidos.length === 1 ? 'selecionado' : 'selecionados'}</strong> · {formatarMb(bytesEscolhidos)} em uso. A RAM que sobra é medida depois, não estimada.
          </span>
          <button type="button" className={`${styles.botao} ${styles.perigo}`} disabled={escolhidos.length === 0} onClick={() => setConfirmando(true)}>
            <X size={14} aria-hidden="true" />
            Fechar {escolhidos.length} {escolhidos.length === 1 ? 'programa' : 'programas'}
          </button>
        </div>
      )}

      {confirmando && (
        <Confirmacao
          titulo={`Fechar ${escolhidos.length} ${escolhidos.length === 1 ? 'programa' : 'programas'}?`}
          rotuloConfirmar={`Fechar ${escolhidos.length} ${escolhidos.length === 1 ? 'programa' : 'programas'}`}
          destrutiva
          onCancelar={() => setConfirmando(false)}
          onConfirmar={() => {
            setConfirmando(false)
            void r.fechar()
          }}
        >
          <p className={styles.muted}>Vou medir a RAM livre, fechar, esperar 3 s e medir de novo.</p>
          <Aviso />
          <p className={styles.muted}>Fechar processo não tem Desfazer. Depois você pode usar &quot;Reabrir&quot;, que não devolve o que foi perdido.</p>
          <ul className={styles.itensPainel}>
            {escolhidos.map(g => (
              <li key={chaveGrupo(g)}>
                <span style={{ flex: 1 }}>{g.nome_exibicao}</span>
                <span className={styles.mono}>{formatarMb(g.bytes)}</span>
              </li>
            ))}
          </ul>
          <p className={styles.muted}>Fica no histórico por 30 dias. Sistema, antivírus, anticheat e o OtimizaAí não entram na lista.</p>
        </Confirmacao>
      )}
    </div>
  )
}
