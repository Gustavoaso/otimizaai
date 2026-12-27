import { useState } from 'react'
import { AlertTriangle, RefreshCw, SlidersHorizontal, Undo2 } from 'lucide-react'
import type { Carga } from '../../hooks/useOtimizacoes'
import {
  textoFonteGanho,
  tempoRelativo,
  type ItemAjuste,
} from '../../hooks/otimizacoes'
import { Centro } from './Centro'
import { Chip } from './Chips'
import { Confirmacao } from './Confirmacao'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import styles from './Otimizacoes.module.css'

interface Props {
  carga: Carga<{ ajustes: ItemAjuste[] }>
  ocupado: boolean
  onAplicarAjuste: (item: ItemAjuste) => void
  onDesfazer: (registroId: number) => void
  onRecarregar: () => void
}

const CATEGORIAS: { id: ItemAjuste['categoria']; titulo: string }[] = [
  { id: 'desempenho', titulo: 'Desempenho' },
  { id: 'privacidade_conforto', titulo: 'Privacidade e conforto' },
]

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

export function AbaAjustes({ carga, ocupado, onAplicarAjuste, onDesfazer, onRecarregar }: Props) {
  const [confirmando, setConfirmando] = useState<ItemAjuste | null>(null)
  // Lido uma vez ao abrir: só serve para "há 2 dias"
  const [agora] = useState(() => Date.now() / 1000)

  if (carga.tipo === 'carregando') {
    return (
      <Centro papel="status" icone={<SlidersHorizontal size={24} strokeWidth={1.5} aria-hidden="true" />} titulo="Lendo os ajustes…" texto="O app só lê as configurações. Nada é alterado.">
        <BarraIndeterminada />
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

  const { ajustes } = carga.dados

  return (
    <div className={styles.rolagem}>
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
              <div className={`${styles.lista} mv-cascata`}>
                {itens.map(item => (
                  <Linha key={item.ajuste} item={item} agora={agora} ocupado={ocupado} onAplicar={() => setConfirmando(item)} onDesfazer={onDesfazer} />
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

      {confirmando && (
        <Confirmacao
          titulo={`Aplicar: ${confirmando.titulo}?`}
          rotuloConfirmar="Aplicar"
          onCancelar={() => setConfirmando(null)}
          onConfirmar={() => {
            onAplicarAjuste(confirmando)
            setConfirmando(null)
          }}
        >
          <p className={styles.muted}>{confirmando.descricao}</p>
          <p className={styles.muted}>O valor anterior fica guardado por 30 dias e você pode usar Desfazer. Não pede administrador.</p>
        </Confirmacao>
      )}
    </div>
  )
}
