import { useState } from 'react'
import { AlertTriangle, RefreshCw, SlidersHorizontal, Undo2 } from 'lucide-react'
import type { Carga } from '../../hooks/useOtimizacoes'
import {
  textoFonteGanho,
  tempoRelativo,
  type ItemAjuste,
  type ItemPerfil,
  type ListaInicializacao,
  type Perfil,
  type PerfilId,
} from '../../hooks/otimizacoes'
import { Centro } from './Centro'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import styles from './Otimizacoes.module.css'

interface Props {
  carga: Carga<{ ajustes: ItemAjuste[]; perfis: Perfil[] }>
  inicializacao: Carga<ListaInicializacao>
  ocupado: boolean
  onAplicarAjuste: (item: ItemAjuste) => void
  onAplicarPerfil: (perfil: Perfil, itens: ItemPerfil[], apps: string[]) => void
  onDesfazer: (registroId: number) => void
  onRecarregar: () => void
}

const CATEGORIAS: { id: ItemAjuste['categoria']; titulo: string }[] = [
  { id: 'desempenho', titulo: 'Desempenho' },
  { id: 'privacidade_conforto', titulo: 'Privacidade e conforto' },
]

const chaveItem = (i: ItemPerfil) => (i.tipo === 'ajuste' ? i.ajuste : 'inicializacao')

interface PainelProps {
  perfil: Perfil
  titulos: Record<string, string>
  apps: Carga<ListaInicializacao>
  ocupado: boolean
  onRevisar: (itens: ItemPerfil[], apps: string[]) => void
  onVerOutro: (id: PerfilId) => void
  onFechar: () => void
}

// Itens do perfil abertos para conferir: tudo do perfil vem marcado, os apps não (RN24a.2)
function PainelPerfil({ perfil, titulos, apps, ocupado, onRevisar, onVerOutro, onFechar }: PainelProps) {
  const [itensMarcados, setItensMarcados] = useState<ReadonlySet<string>>(new Set(perfil.itens.map(chaveItem)))
  const [appsMarcados, setAppsMarcados] = useState<ReadonlySet<string>>(new Set())

  if (perfil.vazio) {
    return (
      <div className={styles.painel}>
        <h2 className={styles.h2}>{perfil.titulo} não tem ajustes neste sistema</h2>
        <p className={styles.muted}>
          Os itens deste perfil são do Windows. Neste sistema o OtimizaAí não mexe nisso, então o perfil fica vazio.
        </p>
        <div className={styles.acoes}>
          <button type="button" className={styles.botao} onClick={() => onVerOutro('dia_a_dia')}>
            Ver Dia a dia
          </button>
          <button type="button" className={styles.botao} onClick={onFechar}>
            Voltar aos perfis
          </button>
        </div>
      </div>
    )
  }

  const alternar = <T,>(atual: ReadonlySet<T>, valor: T) => {
    const novo = new Set(atual)
    if (!novo.delete(valor)) novo.add(valor)
    return novo
  }
  const itens = perfil.itens.filter(i => itensMarcados.has(chaveItem(i)))
  const comApps = itensMarcados.has('inicializacao')

  return (
    <div className={styles.painel}>
      <h2 className={styles.h2}>Perfil {perfil.titulo}</h2>
      <ul className={styles.itensPainel}>
        {perfil.itens.map(i => {
          const chave = chaveItem(i)
          const nome = i.tipo === 'ajuste' ? (titulos[i.ajuste] ?? i.ajuste) : 'Apps de inicialização'
          return (
            <li key={chave} style={{ flexWrap: 'wrap' }}>
              <input
                type="checkbox"
                className={styles.caixa}
                id={`perfil-${perfil.id}-${chave}`}
                checked={itensMarcados.has(chave)}
                onChange={() => setItensMarcados(a => alternar(a, chave))}
              />
              <label htmlFor={`perfil-${perfil.id}-${chave}`}>{nome}</label>
              {i.tipo === 'inicializacao' && comApps && (
                <div className={styles.subApps} style={{ flexBasis: '100%' }}>
                  <span className={styles.muted}>Nenhum app vem marcado. Marque os que não devem iniciar com o sistema.</span>
                  {apps.tipo === 'pronto' && apps.dados.apps.filter(a => a.ativo).length > 0 ? (
                    <ul>
                      {apps.dados.apps
                        .filter(a => a.ativo)
                        .map(a => (
                          <li key={a.id}>
                            <label>
                              <input
                                type="checkbox"
                                className={styles.caixa}
                                checked={appsMarcados.has(a.id)}
                                onChange={() => setAppsMarcados(s => alternar(s, a.id))}
                              />
                              {a.nome}
                            </label>
                          </li>
                        ))}
                    </ul>
                  ) : (
                    <span className={styles.muted}>
                      {apps.tipo === 'carregando'
                        ? 'Lendo os apps de inicialização…'
                        : apps.tipo === 'erro'
                          ? 'Não consegui ler os apps de inicialização.'
                          : 'Nenhum app inicia com o sistema.'}
                    </span>
                  )}
                </div>
              )}
            </li>
          )
        })}
      </ul>
      <div className={styles.acoes}>
        <button
          type="button"
          className={`${styles.botao} ${styles.primario}`}
          disabled={ocupado || itens.length === 0}
          onClick={() => onRevisar(itens, comApps ? [...appsMarcados] : [])}
        >
          Revisar e aplicar
        </button>
        <button type="button" className={styles.botao} onClick={onFechar}>
          Fechar
        </button>
      </div>
    </div>
  )
}

function Linha({ item, agora, ocupado, onAplicar, onDesfazer }: { item: ItemAjuste; agora: number; ocupado: boolean; onAplicar: () => void; onDesfazer: (id: number) => void }) {
  return (
    <div className={styles.linha}>
      <div className={styles.estado}>
        {item.erro_leitura ? (
          <Chip tom="aviso">Sem leitura</Chip>
        ) : item.aplicado ? (
          <Chip tom="ok">Aplicado</Chip>
        ) : (
          <Chip tom="neutro">Não aplicado</Chip>
        )}
      </div>
      <div className={styles.textoLinha}>
        <div className={styles.tituloLinha}>
          <span className={styles.nomeProcesso}>{item.titulo}</span>
        </div>
        <div className={styles.muted}>{item.descricao}</div>
        <div className={styles.chips} style={{ marginTop: 6 }}>
          <Chip tom="neutro">Risco baixo</Chip>
          <Chip tom="neutro">{textoFonteGanho(item.fonte_ganho)}</Chip>
          {item.exige_admin ? <Chip tom="aviso" bloqueado>Administrador</Chip> : <Chip tom="neutro">Sem administrador</Chip>}
          {item.aplicado && item.aplicado_em !== null && <Chip tom="neutro">Aplicado {tempoRelativo(item.aplicado_em, agora)}</Chip>}
        </div>
        {item.erro_leitura && <div className={styles.muted} style={{ marginTop: 4 }}>{item.erro_leitura}</div>}
      </div>
      <div className={styles.acaoLinha}>
        {item.aplicado && item.registro_id !== null && (
          <button type="button" className={styles.botao} disabled={ocupado} aria-label={`Desfazer ${item.titulo}`} onClick={() => onDesfazer(item.registro_id as number)}>
            <Undo2 size={14} aria-hidden="true" />
            Desfazer
          </button>
        )}
        {!item.aplicado && !item.erro_leitura && (
          <button type="button" className={styles.botao} disabled={ocupado} aria-label={`Aplicar ${item.titulo}`} onClick={onAplicar}>
            Aplicar
          </button>
        )}
      </div>
    </div>
  )
}

type Confirmando = { tipo: 'ajuste'; item: ItemAjuste } | { tipo: 'perfil'; perfil: Perfil; itens: ItemPerfil[]; apps: string[] }

export function AbaAjustes({ carga, inicializacao, ocupado, onAplicarAjuste, onAplicarPerfil, onDesfazer, onRecarregar }: Props) {
  const [aberto, setAberto] = useState<PerfilId | null>(null)
  const [confirmando, setConfirmando] = useState<Confirmando | null>(null)
  // Lido uma vez ao abrir: só serve para "há 2 dias"
  const [agora] = useState(() => Date.now() / 1000)

  if (carga.tipo === 'carregando') {
    return (
      <Centro papel="status" icone={<SlidersHorizontal size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo os ajustes…" texto="O app só lê as configurações. Nada é alterado.">
        <div className={styles.progresso} aria-hidden="true"><i /></div>
      </Centro>
    )
  }
  if (carga.tipo === 'erro') {
    return (
      <Centro papel="alert" icone={<AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Não consegui ler os ajustes" texto={carga.mensagem}>
        <button type="button" className={styles.botao} onClick={onRecarregar}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </Centro>
    )
  }

  const { ajustes, perfis } = carga.dados
  const titulos = Object.fromEntries(ajustes.map(a => [a.ajuste, a.titulo]))
  const perfilAberto = perfis.find(p => p.id === aberto) ?? null

  return (
    <div className={styles.rolagem}>
      <div className={styles.perfis} role="group" aria-label="Perfis">
        {perfis.map(p => (
          <button
            key={p.id}
            type="button"
            className={`${styles.perfil} ${aberto === p.id ? styles.perfilAtivo : ''}`}
            aria-pressed={aberto === p.id}
            onClick={() => setAberto(a => (a === p.id ? null : p.id))}
          >
            <span className={styles.h2}>{p.titulo}</span>
            <span className={styles.muted}>{p.descricao}</span>
            <span className={styles.chips}>
              {p.vazio ? <Chip tom="neutro">Vazio neste sistema</Chip> : <Chip tom="neutro">{p.itens.length} {p.itens.length === 1 ? 'item' : 'itens'}</Chip>}
              <Chip tom="neutro">Sem administrador</Chip>
              <Chip tom="neutro">Risco baixo</Chip>
            </span>
          </button>
        ))}
      </div>

      {perfilAberto && (
        <PainelPerfil
          key={perfilAberto.id}
          perfil={perfilAberto}
          titulos={titulos}
          apps={inicializacao}
          ocupado={ocupado}
          onRevisar={(itens, apps) => setConfirmando({ tipo: 'perfil', perfil: perfilAberto, itens, apps })}
          onVerOutro={setAberto}
          onFechar={() => setAberto(null)}
        />
      )}

      {ajustes.length === 0 ? (
        <Centro icone={<SlidersHorizontal size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Nenhum ajuste disponível" texto="Este sistema não tem ajustes na Onda 1." />
      ) : (
        CATEGORIAS.map(cat => {
          const itens = ajustes.filter(a => a.categoria === cat.id)
          if (itens.length === 0) return null
          return (
            <section key={cat.id} aria-labelledby={`cat-${cat.id}`}>
              <h2 id={`cat-${cat.id}`} className={styles.secao}>
                {cat.titulo} · {itens.length} {itens.length === 1 ? 'item' : 'itens'}
              </h2>
              <div className={styles.lista}>
                {itens.map(item => (
                  <Linha key={item.ajuste} item={item} agora={agora} ocupado={ocupado} onAplicar={() => setConfirmando({ tipo: 'ajuste', item })} onDesfazer={onDesfazer} />
                ))}
              </div>
            </section>
          )
        })
      )}

      <section aria-labelledby="onda3">
        <h2 id="onda3" className={styles.secao}>Exigem administrador · chega na Onda 3</h2>
        <div className={`${styles.card} ${styles.linhaBloqueada}`}>
          <p className={styles.muted}>
            Estes ajustes mexem em partes protegidas do sistema. Por enquanto o OtimizaAí não pede permissão de administrador, então nada aqui pode ser ligado.
          </p>
          <div className={styles.chips} style={{ marginTop: 10 }}>
            <Chip tom="neutro" bloqueado>Exige administrador</Chip>
          </div>
        </div>
      </section>

      {confirmando?.tipo === 'ajuste' && (
        <Confirmacao
          titulo={`Aplicar: ${confirmando.item.titulo}?`}
          rotuloConfirmar="Aplicar"
          onCancelar={() => setConfirmando(null)}
          onConfirmar={() => {
            onAplicarAjuste(confirmando.item)
            setConfirmando(null)
          }}
        >
          <p className={styles.muted}>{confirmando.item.descricao}</p>
          <p className={styles.muted}>O valor anterior fica guardado por 30 dias e você pode usar Desfazer. Não pede administrador.</p>
        </Confirmacao>
      )}

      {confirmando?.tipo === 'perfil' && (
        <Confirmacao
          titulo={`Aplicar o perfil ${confirmando.perfil.titulo}?`}
          rotuloConfirmar="Aplicar perfil"
          onCancelar={() => setConfirmando(null)}
          onConfirmar={() => {
            onAplicarPerfil(confirmando.perfil, confirmando.itens, confirmando.apps)
            setConfirmando(null)
            setAberto(null)
          }}
        >
          <ul className={styles.itensPainel}>
            {confirmando.itens.map(i => (
              <li key={chaveItem(i)}>
                {i.tipo === 'ajuste'
                  ? (titulos[i.ajuste] ?? i.ajuste)
                  : confirmando.apps.length > 0
                    ? `Desligar ${confirmando.apps.length} ${confirmando.apps.length === 1 ? 'app' : 'apps'} da inicialização`
                    : 'Apps de inicialização: nenhum app marcado, nada a fazer'}
              </li>
            ))}
          </ul>
          <p className={styles.muted}>Cada valor anterior fica guardado por 30 dias. Depois você pode usar &quot;Desfazer o perfil&quot;.</p>
        </Confirmacao>
      )}
    </div>
  )
}
