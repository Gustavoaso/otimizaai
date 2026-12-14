import { useState } from 'react'
import { AlertTriangle, Check, Power, RefreshCw } from 'lucide-react'
import type { Carga } from '../../hooks/useOtimizacoes'
import { ativosPrevistos, type ListaInicializacao, type Mudanca } from '../../hooks/otimizacoes'
import { Centro } from './Centro'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import styles from './Otimizacoes.module.css'

interface Props {
  carga: Carga<ListaInicializacao>
  mudancas: Mudanca[]
  marcas: ReadonlyMap<string, boolean>
  ocupado: boolean
  onAlternar: (id: string, ligar: boolean, ativoAgora: boolean) => void
  onLimpar: () => void
  onAplicar: (mudancas: Mudanca[]) => void
  onRecarregar: () => void
}

type Filtro = 'todos' | 'iniciam' | 'nao_iniciam'

export function AbaInicializacao({ carga, mudancas, marcas, ocupado, onAlternar, onLimpar, onAplicar, onRecarregar }: Props) {
  const [filtro, setFiltro] = useState<Filtro>('todos')
  const [busca, setBusca] = useState('')
  const [revisando, setRevisando] = useState(false)

  if (carga.tipo === 'carregando') {
    return (
      <Centro papel="status" icone={<Power size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo os apps de inicialização…" texto="Só os itens do seu usuário. Nada é alterado.">
        <div className={styles.progresso} aria-hidden="true"><i /></div>
      </Centro>
    )
  }
  if (carga.tipo === 'erro') {
    return (
      <Centro papel="alert" icone={<AlertTriangle size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Não consegui ler os apps de inicialização" texto={carga.mensagem}>
        <button type="button" className={styles.botao} onClick={onRecarregar}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </Centro>
    )
  }

  const { apps, ativos } = carga.dados
  if (apps.length === 0) {
    return (
      <Centro
        icone={<Power size={24} strokeWidth={1.5} aria-hidden="true" />}
        titulo="Nenhum app inicia com o sistema"
        texto="Não há nada para desligar. Se um programa novo passar a iniciar sozinho, ele aparece aqui. Só olho os itens do seu usuário."
      >
        <button type="button" className={styles.botao} onClick={onRecarregar}>
          <RefreshCw size={14} aria-hidden="true" />
          Verificar de novo
        </button>
      </Centro>
    )
  }

  const nIniciam = apps.filter(a => a.ativo).length
  const visiveis = apps.filter(a => {
    if (filtro === 'iniciam' && !a.ativo) return false
    if (filtro === 'nao_iniciam' && a.ativo) return false
    return a.nome.toLowerCase().includes(busca.trim().toLowerCase())
  })
  const filtros: { id: Filtro; titulo: string }[] = [
    { id: 'todos', titulo: `Todos ${apps.length}` },
    { id: 'iniciam', titulo: `Iniciam ${nIniciam}` },
    { id: 'nao_iniciam', titulo: `Não iniciam ${apps.length - nIniciam}` },
  ]
  const previstos = ativosPrevistos(ativos, mudancas)
  const nomeDe = (id: string) => apps.find(a => a.id === id)?.nome ?? id

  return (
    <>
      <div className={styles.rolagem}>
        <div className={styles.card}>
          <div className={styles.resumo}>
            <div>
              <div className={styles.eyebrow}>Apps ativos na inicialização</div>
              <div className={styles.numeroGrande}>{ativos}</div>
            </div>
            {mudancas.length > 0 && (
              <div>
                <div className={styles.eyebrow}>Depois de aplicar</div>
                <div className={styles.numeroGrande}>{previstos}</div>
              </div>
            )}
          </div>
          <p className={styles.muted} style={{ marginTop: 8 }}>
            Contar apps é o que o OtimizaAí mede aqui; não prometo tempo de inicialização. Nenhum app vem marcado: o perfil Dia a dia inclui este item, mas quem escolhe é você. Desligar não apaga o programa; ligar de novo restaura.
          </p>
        </div>

        <div className={styles.filtros}>
          <div className={styles.abas} role="group" aria-label="Filtro de apps">
            {filtros.map(f => (
              <button key={f.id} type="button" aria-pressed={filtro === f.id} className={`${styles.aba} ${filtro === f.id ? styles.abaAtiva : ''}`} onClick={() => setFiltro(f.id)}>
                {f.titulo}
              </button>
            ))}
          </div>
          <input type="search" className={styles.busca} placeholder="Buscar app" aria-label="Buscar app" value={busca} onChange={e => setBusca(e.target.value)} />
        </div>

        {visiveis.length === 0 ? (
          <p className={styles.muted}>Nenhum app corresponde ao filtro.</p>
        ) : (
          <div className={styles.lista}>
            {visiveis.map(a => {
              const marca = marcas.get(a.id)
              const ligado = marca ?? a.ativo
              return (
                <div key={a.id} className={`${styles.linha} ${marca === undefined ? '' : styles.linhaPendente}`}>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={ligado}
                    aria-label={`Iniciar ${a.nome} com o sistema`}
                    className={`${styles.interruptor} ${ligado ? styles.interruptorLigado : ''}`}
                    disabled={ocupado}
                    onClick={() => onAlternar(a.id, !ligado, a.ativo)}
                  >
                    <i>{ligado && <Check size={10} strokeWidth={3} aria-hidden="true" />}</i>
                  </button>
                  <div className={styles.textoLinha}>
                    <div className={styles.nomeProcesso}>{a.nome}</div>
                    <div className={`${styles.muted} ${styles.mono}`}>{a.origem} · {a.comando}</div>
                  </div>
                  {marca !== undefined && <Chip tom="aviso">Pendente</Chip>}
                  {ligado ? <Chip tom="neutro">Inicia com o sistema</Chip> : <Chip tom="info">Não vai iniciar</Chip>}
                </div>
              )
            })}
          </div>
        )}
      </div>

      {mudancas.length > 0 && (
        <div className={styles.barraAcao} role="region" aria-label="Mudanças pendentes">
          <span className={styles.muted}>
            <strong>{mudancas.length} {mudancas.length === 1 ? 'mudança pendente' : 'mudanças pendentes'}</strong>. Nada muda até você aplicar.
          </span>
          <button type="button" className={styles.botao} onClick={onLimpar}>Limpar marcações</button>
          <button type="button" className={`${styles.botao} ${styles.primario}`} disabled={ocupado} onClick={() => setRevisando(true)}>
            Revisar e aplicar
          </button>
        </div>
      )}

      {revisando && (
        <Confirmacao
          titulo={`Aplicar ${mudancas.length} ${mudancas.length === 1 ? 'mudança' : 'mudanças'} na inicialização?`}
          rotuloConfirmar="Aplicar"
          onCancelar={() => setRevisando(false)}
          onConfirmar={() => {
            setRevisando(false)
            onAplicar(mudancas)
          }}
        >
          <ul className={styles.itensPainel}>
            {mudancas.map(m => (
              <li key={m.id}>
                <Chip tom={m.ligar ? 'ok' : 'info'}>{m.ligar ? 'Ligar' : 'Desligar'}</Chip>
                {nomeDe(m.id)}
              </li>
            ))}
          </ul>
          <p className={styles.muted}>Os programas continuam instalados. O valor anterior fica guardado por 30 dias, com Desfazer.</p>
        </Confirmacao>
      )}
    </>
  )
}
