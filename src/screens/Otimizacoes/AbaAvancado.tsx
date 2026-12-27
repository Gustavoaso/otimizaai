import type { ReactNode } from 'react'
import { Activity, AlertTriangle, Check, CircleHelp, CircleX, Cpu, KeyRound, Loader, Lock, Monitor, RefreshCw, RotateCcw, ShieldAlert, ShieldOff, Undo2 } from 'lucide-react'
import { itemAguardando, type ItemAvancado, type ItemVisivelAvancado, type ListaAvancado, type PlanoVisivel, type ResultadoAcao } from '../../hooks/avancado'
import type { Carga } from '../../hooks/useOtimizacoes'
import { Centro } from './Centro'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import { SecaoDns } from './SecaoDns'
import { SecaoDrivers } from './SecaoDrivers'
import { SecaoPagefile } from './SecaoPagefile'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import styles from './Otimizacoes.module.css'

const ICONE_ITEM: Record<ItemAvancado, ReactNode> = {
  telemetria: <Activity size={18} aria-hidden="true" />,
  hags: <Monitor size={18} aria-hidden="true" />,
  vbs_hvci: <ShieldOff size={18} aria-hidden="true" />,
  mitigacoes_cpu: <Cpu size={18} aria-hidden="true" />,
}

interface Props {
  carga: Carga<ListaAvancado>
  plano: PlanoVisivel | null
  /** Item com pedido em andamento nesta sessão */
  esperando: ItemAvancado | null
  resultados: Partial<Record<ItemAvancado, ResultadoAcao>>
  erro: string | null
  /** Outra ação das Otimizações está rodando: a trava é única no backend */
  ocupadoGeral: boolean
  onPedir: (item: ItemAvancado, acao: 'aplicar' | 'desfazer') => void
  onConfirmar: () => void
  onCancelarPlano: () => void
  onRecarregar: () => void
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

/** Nota do que aconteceu com o item: o resultado da sessão vence; o estado lido do registro vem depois */
function notaDoItem(item: ItemVisivelAvancado, resultado: ResultadoAcao | undefined, aguardando: boolean): ReactNode {
  if (aguardando) {
    return (
      <Nota tom="info" icone={<KeyRound size={13} aria-hidden="true" />}>
        O Windows pediu permissão de administrador. Confirme para continuar.
      </Nota>
    )
  }
  if (resultado?.estado === 'negado') {
    return (
      <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
        <b>Permissão negada. Nada foi alterado.</b> O item continua como estava.
      </Nota>
    )
  }
  if (resultado?.estado === 'falhou') {
    return (
      <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
        <b>Não foi possível concluir.</b> {resultado.motivo ?? 'O item continua como estava.'}
      </Nota>
    )
  }
  if (resultado?.estado === 'desfeito') {
    return (
      <Nota tom="ok" icone={<Check size={13} aria-hidden="true" />}>
        <b>Desfeito.</b> O valor anterior voltou{item.vale === 'apos_reiniciar' ? '. Vale após reiniciar o Windows' : ''}.
      </Nota>
    )
  }
  if (item.indisponivel) {
    return (
      <Nota tom="neutra" icone={<Lock size={13} aria-hidden="true" />}>
        <b>Indisponível:</b> {item.indisponivel}
      </Nota>
    )
  }
  if (item.erro_leitura) {
    return (
      <Nota tom="neutra" icone={<AlertTriangle size={13} aria-hidden="true" />}>
        <b>Sem leitura:</b> {item.erro_leitura}
      </Nota>
    )
  }
  if (item.aplicado) {
    return (
      <Nota tom="ok" icone={<Check size={13} aria-hidden="true" />}>
        <b>Aplicado.</b> {item.reinicio_pendente ? 'Vale após reiniciar o Windows. ' : ''}Valor anterior guardado.
      </Nota>
    )
  }
  return null
}

function Linha({ item, resultado, aguardando, travado, onPedir }: { item: ItemVisivelAvancado; resultado: ResultadoAcao | undefined; aguardando: boolean; travado: boolean; onPedir: Props['onPedir'] }) {
  const alto = item.risco === 'alto'
  const falhou = resultado?.estado === 'negado' || resultado?.estado === 'falhou'
  // Há valor guardado: já aplicado, aplicação parcial lida do registro ou falha que devolveu registro_id
  const podeDesfazer = item.registro_id !== null || (resultado?.estado === 'falhou' && resultado.registro_id != null)

  let acao: ReactNode = null
  if (aguardando) {
    acao = (
      <Chip tom="info" icone={<Loader size={13} className={styles.girar} aria-hidden="true" />}>
        Aguardando permissão
      </Chip>
    )
  } else if (item.indisponivel) {
    acao = <Chip tom="neutro" bloqueado>Indisponível</Chip>
  } else if (item.erro_leitura) {
    acao = null
  } else if (podeDesfazer) {
    // Aplicação parcial também deixa valor guardado: o Desfazer vem antes de "Tentar de novo"
    acao = (
      <button type="button" className={`${styles.botao} ${styles.pequeno}`} disabled={travado} aria-label={`Desfazer ${item.titulo}`} onClick={() => onPedir(item.item, 'desfazer')}>
        <Undo2 size={13} aria-hidden="true" />
        Desfazer
      </button>
    )
  } else if (falhou && resultado) {
    acao = (
      <button type="button" className={`${styles.botao} ${styles.pequeno}`} disabled={travado} aria-label={`Tentar de novo: ${item.titulo}`} onClick={() => onPedir(item.item, resultado.acao)}>
        Tentar de novo
      </button>
    )
  } else if (item.aplicado) {
    acao = null
  } else {
    acao = (
      <button type="button" className={`${styles.botao} ${styles.pequeno} ${alto ? styles.perigo : ''}`} disabled={travado} aria-label={`Aplicar ${item.titulo}`} onClick={() => onPedir(item.item, 'aplicar')}>
        {alto ? 'Aplicar…' : 'Aplicar'}
      </button>
    )
  }

  // Os outros itens ficam travados (e mais apagados) enquanto um espera o UAC
  const apagada = travado && !aguardando
  return (
    <div className={`${styles.linha} ${styles.linhaAvancado} ${apagada ? styles.linhaTravada : ''}`}>
      <span className={styles.tile}>{ICONE_ITEM[item.item]}</span>
      <div className={styles.textoLinha}>
        <div className={styles.nomeProcesso}>{item.titulo}</div>
        <div className={styles.muted}>{item.descricao}</div>
        <div className={styles.chips} style={{ marginTop: 7 }}>
          {item.risco === 'alto' ? (
            <Chip tom="critico" icone={<ShieldAlert size={12} aria-hidden="true" />}>Risco alto</Chip>
          ) : (
            <Chip tom="aviso">Risco {item.risco === 'medio' ? 'médio' : 'baixo'}</Chip>
          )}
          {item.vale === 'apos_reiniciar' ? (
            <Chip tom={item.reinicio_pendente ? 'info' : 'neutro'} icone={<RotateCcw size={12} aria-hidden="true" />}>Vale após reiniciar</Chip>
          ) : (
            <Chip tom="neutro" icone={<Check size={12} aria-hidden="true" />}>Vale na hora</Chip>
          )}
        </div>
        {notaDoItem(item, resultado, aguardando)}
      </div>
      <div className={styles.acaoLinha}>{acao}</div>
    </div>
  )
}

export function AbaAvancado({ carga, plano, esperando, resultados, erro, ocupadoGeral, onPedir, onConfirmar, onCancelarPlano, onRecarregar }: Props) {
  if (carga.tipo === 'carregando') {
    return (
      <Centro papel="status" icone={<ShieldAlert size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo o Avançado…" texto="O app só lê o registro. Nada é alterado.">
        <BarraIndeterminada />
      </Centro>
    )
  }
  if (carga.tipo === 'erro') {
    return (
      <Centro papel="alert" icone={<AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Não consegui ler o Avançado" texto={carga.mensagem}>
        <button type="button" className={styles.botao} onClick={onRecarregar}>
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
        <Centro icone={<Lock size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Avançado indisponível neste sistema" texto={lista.motivo ?? 'Disponível só no Windows.'} />
        <SecaoDrivers />
        <SecaoDns />
        <SecaoPagefile />
      </div>
    )
  }

  const aguardandoLista = itemAguardando(lista.fase)
  const travado = ocupadoGeral || esperando !== null || aguardandoLista !== null

  return (
    <div className={styles.rolagem}>
      {erro && (
        <p role="alert" className={`${styles.avisoCritico} ${styles.muted}`}>
          {erro}
        </p>
      )}

      <section aria-labelledby="avancado-titulo">
        <div className={styles.lista}>
          <div style={{ padding: '14px 16px 4px' }}>
            <div className={styles.cabecalhoCard}>
              <ShieldAlert size={16} color="var(--crit)" aria-hidden="true" />
              <h2 id="avancado-titulo" className={styles.h2}>Avançado</h2>
              <span style={{ marginLeft: 'auto' }}>
                <Chip tom="info" icone={<KeyRound size={13} aria-hidden="true" />}>Administrador</Chip>
              </span>
            </div>
            <p className={styles.muted} style={{ marginTop: 4 }}>Reduz a segurança do computador. Só Windows.</p>
          </div>
          {lista.itens.map(item => (
            <Linha
              key={item.item}
              item={item}
              resultado={resultados[item.item]}
              aguardando={esperando === item.item || aguardandoLista === item.item}
              travado={travado}
              onPedir={onPedir}
            />
          ))}
        </div>
      </section>

      <section aria-labelledby="mitos-titulo">
        <div className={styles.lista} style={{ marginTop: 20 }}>
          <div style={{ padding: '14px 16px 4px' }}>
            <div className={styles.cabecalhoCard}>
              <CircleHelp size={16} aria-hidden="true" />
              <h2 id="mitos-titulo" className={styles.h2}>Mitos</h2>
              <span className={styles.muted}>· {lista.mitos.length} cartões, só leitura</span>
            </div>
            <p className={styles.muted} style={{ marginTop: 4 }}>Dicas comuns na internet. O OtimizaAí não oferece botão para nenhuma.</p>
          </div>
          {lista.mitos.map(m => (
            <div key={m.titulo} className={`${styles.linha} ${styles.linhaAvancado}`}>
              <span className={styles.tile}><CircleHelp size={18} aria-hidden="true" /></span>
              <div className={styles.textoLinha}>
                <div className={styles.nomeProcesso}>{m.titulo}</div>
                <div className={styles.muted}>{m.motivo}</div>
              </div>
              <Chip tom="neutro" icone={<CircleHelp size={12} aria-hidden="true" />}>{m.selo}</Chip>
            </div>
          ))}
        </div>
      </section>

      <SecaoDrivers />

      <SecaoDns />

      <SecaoPagefile />

      {plano && (
        <Confirmacao
          titulo={`Desligar ${plano.titulo}?`}
          rotuloConfirmar={`Desligar ${plano.titulo}`}
          destrutiva
          onCancelar={onCancelarPlano}
          onConfirmar={onConfirmar}
        >
          <div className={`${styles.aviso} ${styles.avisoCritico}`} role="note">
            <AlertTriangle size={18} aria-hidden="true" />
            <div>
              <b>{plano.aviso ?? 'Isso reduz a segurança do Windows.'}</b>
              <div className={styles.muted} style={{ color: 'var(--text-primary)', marginTop: 3 }}>
                Programas maliciosos passam a ter mais chance de atacar o computador.
              </div>
            </div>
          </div>
          <p className={styles.muted}>
            {plano.vale === 'apos_reiniciar' ? 'Só vale depois de reiniciar o Windows. ' : ''}O Windows vai pedir permissão de administrador. O valor atual fica guardado e dá para desfazer.
          </p>
        </Confirmacao>
      )}
    </div>
  )
}
