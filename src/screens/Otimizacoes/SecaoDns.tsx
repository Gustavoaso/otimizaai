import { useState, type ReactNode } from 'react'
import { AlertTriangle, Check, CircleX, Info, KeyRound, Loader, Monitor, Network, RefreshCw, Undo2 } from 'lucide-react'
import type { AdaptadorDns, ListaDns, ServidorDns } from '../../hooks/dns'
import { useDns } from '../../hooks/useDns'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import styles from './Otimizacoes.module.css'

const PRIVACIDADE = 'ao trocar, as consultas de nome (os sites que você acessa) passam a ir ao servidor escolhido, um terceiro, e não ao seu provedor. O app não promete mudança de velocidade.'

function Nota({ tom, icone, children }: { tom: 'ok' | 'critica' | 'info' | 'neutra'; icone: ReactNode; children: ReactNode }) {
  const classe = { ok: styles.notaOk, critica: styles.notaCritica, info: styles.notaInfo, neutra: styles.notaNeutra }[tom]
  return (
    <div className={`${styles.nota} ${classe}`}>
      {icone}
      <span>{children}</span>
    </div>
  )
}

interface Acoes {
  trocar: (adaptador: string, servidor: ServidorDns) => Promise<void>
  manter: (adaptador: string) => Promise<void>
  voltar: (adaptador: string) => Promise<void>
  desfazer: (adaptador: string) => Promise<void>
  dispensar: (adaptador: string) => Promise<void>
}

function Contagem({ a, acoes }: { a: AdaptadorDns; acoes: Acoes }) {
  if (a.estado.tipo !== 'contando') return null
  const e = a.estado
  return (
    <div className={styles.contagemDns}>
      <Nota tom={e.lido_confirma ? 'ok' : 'critica'} icone={e.lido_confirma ? <Check size={13} aria-hidden="true" /> : <AlertTriangle size={13} aria-hidden="true" />}>
        {e.lido_confirma ? <><b>DNS agora: {a.atual?.rotulo}</b> (a leitura confirmou)</> : <><b>A leitura ainda não confirmou a troca.</b> Use Voltar agora.</>}
      </Nota>
      <div className={styles.contagemNumero} role="timer" aria-label={`${e.restante_s} segundos restantes`}>
        <span className={styles.mono}>{e.restante_s}</span> s restantes
        <span className={styles.muted}> · Volta ao {e.volta_para}</span>
      </div>
      <div className={styles.barraDns} role="progressbar" aria-label="Tempo restante" aria-valuemin={0} aria-valuemax={60} aria-valuenow={e.restante_s}>
        <i style={{ width: `${Math.min(100, (e.restante_s / 60) * 100)}%` }} />
      </div>
      <p className={styles.muted}>Se a internet parou de funcionar, clique em Voltar agora. O app não testa a rede: vale só a contagem e o seu clique.</p>
      <div className={styles.chips}>
        <button type="button" className={`${styles.botao} ${styles.primario}`} disabled={!e.lido_confirma} onClick={() => void acoes.manter(a.id)}>
          Manter
        </button>
        <button type="button" className={styles.botao} onClick={() => void acoes.voltar(a.id)}>
          Voltar agora
        </button>
      </div>
    </div>
  )
}

function BotaoDesfazer({ a, acoes, travado }: { a: AdaptadorDns; acoes: Acoes; travado: boolean }) {
  return (
    <div className={styles.chips} style={{ marginTop: 8 }}>
      <button type="button" className={`${styles.botao} ${styles.pequeno}`} disabled={travado} aria-label={`Desfazer DNS de ${a.nome}`} onClick={() => void acoes.desfazer(a.id)}>
        <Undo2 size={13} aria-hidden="true" />
        Desfazer
      </button>
      <span className={styles.muted}>Pede administrador</span>
    </div>
  )
}

/** Mensagem do que aconteceu com o adaptador, com ícone e texto; `null` = nada a dizer */
function Mensagem({ a, acoes, travado }: { a: AdaptadorDns; acoes: Acoes; travado: boolean }) {
  const e = a.estado
  const tentarDeNovo = (rotulo = 'Tentar de novo') => (
    <button type="button" className={`${styles.botao} ${styles.pequeno}`} style={{ marginTop: 8 }} disabled={travado} aria-label={`${rotulo}: DNS de ${a.nome}`} onClick={() => void acoes.dispensar(a.id)}>
      {rotulo}
    </button>
  )
  switch (e.tipo) {
    case 'aguardando_permissao':
      return (
        <Nota tom="info" icone={<Loader size={13} className={styles.girar} aria-hidden="true" />}>
          <b>Aguardando a permissão do Windows.</b> Até lá nada mudou no DNS{e.acao === 'aplicar' ? ' e a contagem de 60 s ainda não começou' : ''}.
          {e.servidor && <> Pedido: {e.servidor}.</>}
        </Nota>
      )
    case 'contando':
      return <Contagem a={a} acoes={acoes} />
    case 'mantido':
      return (
        <>
          <Nota tom="ok" icone={<Check size={13} aria-hidden="true" />}>
            <b>DNS mantido.</b> Mantido e confirmado pela leitura. Valor anterior guardado: {e.anterior}.
          </Nota>
          <BotaoDesfazer a={a} acoes={acoes} travado={travado} />
        </>
      )
    case 'pendente':
      return (
        <>
          <Nota tom="critica" icone={<AlertTriangle size={13} aria-hidden="true" />}>
            <b>Pendente.</b> O app foi fechado durante a contagem. A leitura de agora ainda mostra o valor novo. O valor anterior era {e.anterior}. Desfazer volta a ele.
          </Nota>
          <BotaoDesfazer a={a} acoes={acoes} travado={travado} />
        </>
      )
    case 'voltou_sozinho': {
      const motivo = { tempo: 'nenhum clique em Manter em 60 s', voltar_agora: 'você clicou em Voltar agora', reaberto: 'o app foi fechado na contagem e o processo de administrador devolveu o valor' }[e.motivo]
      return (
        <>
          <Nota tom="info" icone={<Info size={13} aria-hidden="true" />}>
            <b>Voltou sozinho ao {e.anterior}.</b> Motivo: {motivo}. A leitura confirmou o valor anterior. Nada mais foi alterado.
          </Nota>
          {tentarDeNovo()}
        </>
      )
    }
    case 'negado':
      return (
        <>
          <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
            <b>Permissão negada. Nada mudou.</b> O Windows não recebeu a permissão de administrador. O DNS segue {e.atual}.
          </Nota>
          {tentarDeNovo()}
        </>
      )
    case 'nao_confirmou':
      return (
        <>
          <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
            <b>Não foi possível confirmar a troca.</b> Motivo: a leitura não bateu com o pedido (esperado {e.esperado}; lido {e.lido}). Por isso o app não diz "aplicado". Nada foi mantido.
            <span className={`${styles.mono} ${styles.muted}`}> {e.termo}</span>
          </Nota>
          {tentarDeNovo()}
        </>
      )
    case 'falhou':
      return (
        <>
          <Nota tom="critica" icone={<CircleX size={13} aria-hidden="true" />}>
            <b>Não foi possível concluir.</b> {e.motivo}
          </Nota>
          {tentarDeNovo()}
        </>
      )
    case 'desfeito':
      return (
        <>
          <Nota tom="ok" icone={<Check size={13} aria-hidden="true" />}>
            <b>Desfeito.</b> A leitura confirmou: {e.anterior}.
          </Nota>
          {tentarDeNovo('Ok')}
        </>
      )
    default:
      return null
  }
}

function Escolha({ a, lista, travado, aoAplicar }: { a: AdaptadorDns; lista: ListaDns; travado: boolean; aoAplicar: (s: ServidorDns) => void }) {
  const marcado = a.atual?.servidor ?? null
  const [escolhido, setEscolhido] = useState<ServidorDns | null>(null)
  const selecionado = escolhido ?? marcado
  const podeAplicar = !travado && selecionado !== null && selecionado !== marcado
  return (
    <div style={{ marginTop: 8 }}>
      <div role="radiogroup" aria-label={`Servidor DNS de ${a.nome}`} className={styles.segmentoDns}>
        {lista.servidores.map(s => (
          <button
            key={s.servidor}
            type="button"
            role="radio"
            aria-checked={selecionado === s.servidor}
            disabled={travado}
            className={`${styles.botao} ${styles.pequeno} ${selecionado === s.servidor ? styles.opcaoMarcada : ''}`}
            onClick={() => setEscolhido(s.servidor)}
          >
            {selecionado === s.servidor && <Check size={12} aria-hidden="true" />}
            {s.nome}
          </button>
        ))}
        <button type="button" className={`${styles.botao} ${styles.pequeno}`} disabled={!podeAplicar} aria-label={`Aplicar DNS em ${a.nome}`} onClick={() => selecionado && aoAplicar(selecionado)}>
          Aplicar
        </button>
      </div>
      {marcado === null && <p className={styles.muted} style={{ marginTop: 6 }}>Nenhuma opção marcada: o valor manual atual fica guardado para o Desfazer.</p>}
    </div>
  )
}

function CartaoAdaptador({ a, lista, acoes, aoAplicar }: { a: AdaptadorDns; lista: ListaDns; acoes: Acoes; aoAplicar: (s: ServidorDns) => void }) {
  const outroOcupado = lista.em_andamento !== null && lista.em_andamento !== a.id
  const ocupado = lista.em_andamento === a.id
  const comMensagem = a.estado.tipo !== 'livre'
  // Escolher servidor só quando nada pede atenção neste adaptador
  const mostrarEscolha = a.estado.tipo === 'livre' && a.atual !== null
  return (
    <div className={`${styles.linha} ${styles.linhaAvancado} ${outroOcupado ? styles.linhaTravada : ''}`}>
      <span className={styles.tile}><Network size={18} aria-hidden="true" /></span>
      <div className={styles.textoLinha}>
        <div className={styles.nomeProcesso}>{a.nome} · {a.descricao}</div>
        {a.atual && (
          <div className={styles.muted}>
            DNS atual: <span className={styles.mono}>{a.atual.rotulo}</span>
          </div>
        )}
        {a.bloqueio && <Nota tom="neutra" icone={<Info size={13} aria-hidden="true" />}>{a.bloqueio}</Nota>}
        {outroOcupado && <p className={styles.muted} style={{ marginTop: 6 }}>Travado: outro adaptador está em troca.</p>}
        {comMensagem && <Mensagem a={a} acoes={acoes} travado={outroOcupado || (ocupado && a.estado.tipo !== 'contando')} />}
        {mostrarEscolha && <Escolha a={a} lista={lista} travado={outroOcupado} aoAplicar={aoAplicar} />}
      </div>
    </div>
  )
}

/** Rede, só DNS (RN24c.2, RN07). O backend conta os 60 s, confirma pela leitura e devolve sozinho o valor anterior */
export function SecaoDns() {
  const dns = useDns()
  const [pedido, setPedido] = useState<{ adaptador: AdaptadorDns; servidor: ServidorDns } | null>(null)
  const lista = dns.carga.tipo === 'pronto' ? dns.carga.dados : null

  let corpo: ReactNode
  if (dns.carga.tipo === 'carregando') {
    corpo = (
      <div role="status" className={styles.driversEstado}>
        <BarraIndeterminada />
        <span className={styles.muted}>Lendo os adaptadores de rede...</span>
      </div>
    )
  } else if (dns.carga.tipo === 'erro') {
    corpo = (
      <div role="alert" className={styles.driversEstado}>
        <b>Não foi possível ler os adaptadores</b>
        <span className={styles.muted}>Motivo: {dns.carga.mensagem}</span>
        <button type="button" className={styles.botao} onClick={() => void dns.recarregar()}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </div>
    )
  } else if (lista && !lista.disponivel) {
    corpo = (
      <div className={styles.driversEstado}>
        <b>Só no Windows</b>
        <span className={styles.muted}>O DNS por adaptador não aparece neste sistema.</span>
      </div>
    )
  } else if (lista?.erro) {
    corpo = (
      <div role="alert" className={styles.driversEstado}>
        <b>Não foi possível ler os adaptadores</b>
        <span className={styles.muted}>Motivo: {lista.erro.motivo}</span>
        <span className={`${styles.mono} ${styles.muted}`}>{lista.erro.termo}</span>
        <button type="button" className={styles.botao} onClick={() => void dns.recarregar()}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </div>
    )
  } else if (lista && lista.adaptadores.length === 0) {
    corpo = (
      <div className={styles.driversEstado}>
        <b>Nenhum adaptador elegível</b>
        <span className={styles.muted}>Só entram adaptadores físicos (Wi-Fi ou Ethernet) conectados. Adaptador desconectado, VPN e rede virtual ficam de fora. Conecte-se a uma rede e verifique de novo.</span>
        <button type="button" className={styles.botao} onClick={() => void dns.recarregar()}>
          <RefreshCw size={14} aria-hidden="true" />
          Verificar de novo
        </button>
      </div>
    )
  } else if (lista) {
    corpo = (
      <>
        {dns.erro && (
          <p role="alert" className={`${styles.avisoCritico} ${styles.muted}`}>
            {dns.erro}
          </p>
        )}
        {lista.adaptadores.map(a => (
          <CartaoAdaptador key={a.id} a={a} lista={lista} acoes={dns} aoAplicar={servidor => setPedido({ adaptador: a, servidor })} />
        ))}
        <p className={styles.muted} style={{ padding: '10px 16px 14px' }}>
          <b>Privacidade:</b> {PRIVACIDADE}
        </p>
      </>
    )
  }

  const servidor = pedido && lista?.servidores.find(s => s.servidor === pedido.servidor)
  return (
    <section aria-labelledby="dns-titulo">
      <div className={styles.lista} style={{ marginTop: 20 }}>
        <div style={{ padding: '14px 16px 4px' }}>
          <div className={styles.cabecalhoCard}>
            <Network size={16} aria-hidden="true" />
            <h2 id="dns-titulo" className={styles.h2}>Rede: servidor DNS</h2>
            <span style={{ marginLeft: 'auto' }} className={styles.chips}>
              {lista && !lista.disponivel ? (
                <Chip tom="neutro" icone={<Monitor size={13} aria-hidden="true" />}>Só no Windows</Chip>
              ) : (
                <Chip tom="info" icone={<KeyRound size={13} aria-hidden="true" />}>Administrador</Chip>
              )}
              {lista && lista.pendentes > 0 && <Chip tom="aviso" icone={<AlertTriangle size={12} aria-hidden="true" />}>{lista.pendentes} pendente{lista.pendentes > 1 ? 's' : ''}</Chip>}
            </span>
          </div>
          <p className={styles.muted} style={{ marginTop: 4 }}>
            Troca só o DNS de cada adaptador, a partir de uma lista fechada. Volta sozinho em 60 s se você não clicar em Manter.
          </p>
        </div>
        {corpo}
      </div>

      {pedido && servidor && (
        <Confirmacao
          titulo={`Trocar o DNS do ${pedido.adaptador.nome}?`}
          rotuloConfirmar="Trocar DNS"
          destrutiva
          onCancelar={() => setPedido(null)}
          onConfirmar={() => {
            void dns.trocar(pedido.adaptador.id, pedido.servidor)
            setPedido(null)
          }}
        >
          <p>
            <b>{servidor.nome}</b>
            {servidor.enderecos.length > 0 && <span className={styles.mono}> · {servidor.enderecos.join(' · ')}</span>}
          </p>
          {servidor.servidor !== 'automatico' && (
            <p className={styles.muted}>
              <b>Privacidade.</b> As consultas de nome passam a ir à {servidor.nome}, um terceiro, e não ao seu provedor.
            </p>
          )}
          <p className={styles.muted}>
            O Windows vai pedir permissão de administrador. Depois você terá <b>60 s</b> para clicar em Manter. Sem clique, volta ao {pedido.adaptador.atual?.rotulo}.
          </p>
        </Confirmacao>
      )}
    </section>
  )
}
