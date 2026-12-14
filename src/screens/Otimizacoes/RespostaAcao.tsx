import { Undo2, X } from 'lucide-react'
import type { Resposta } from '../../hooks/useOtimizacoes'
import { perfilTeveFalha, podeDesfazerPerfil, type ItemMudanca, type ResultadoItemPerfil, type ResultadoInicializacao } from '../../hooks/otimizacoes'
import { Chip } from './Chips'
import styles from './Otimizacoes.module.css'

interface Props {
  resposta: Resposta
  /** id do ajuste -> título, para nomear os itens do perfil */
  titulos: Record<string, string>
  ocupado: boolean
  onDesfazerRegistro: (registroId: number) => void
  onDesfazerLote: (loteId: number) => void
  onDispensar: () => void
}

const TEXTO_ITEM_PERFIL: Record<ResultadoItemPerfil['estado'], string> = {
  aplicado: 'Aplicado',
  ja_aplicado: 'Já estava assim',
  falhou: 'Falhou',
  sem_apps: 'Nenhum app marcado',
}

function ContagemApps({ r }: { r: ResultadoInicializacao }) {
  return (
    <p className={styles.muted}>
      {r.depois === null
        ? `Antes: ${r.antes} apps ativos na inicialização. Não consegui medir o depois.`
        : `Apps ativos na inicialização: ${r.antes} para ${r.depois} (medido agora).`}
    </p>
  )
}

function Item({ i, onDesfazer, ocupado }: { i: ItemMudanca; onDesfazer: (id: number) => void; ocupado: boolean }) {
  const falhou = i.estado === 'falhou'
  return (
    <li className={styles.linhaItem} style={{ paddingLeft: 0 }}>
      <Chip tom={falhou ? 'critico' : i.estado === 'aplicado' ? 'ok' : 'neutro'}>
        {falhou ? 'Falhou' : i.estado === 'aplicado' ? (i.ligar ? 'Ligado' : 'Desligado') : 'Já estava assim'}
      </Chip>
      <span style={{ flex: 1 }}>{i.nome}</span>
      {falhou && i.motivo && <span className={styles.muted}>{i.motivo}</span>}
      {i.registro_id !== null && i.estado === 'aplicado' && (
        <button type="button" className={`${styles.botao} ${styles.pequeno}`} disabled={ocupado} onClick={() => onDesfazer(i.registro_id as number)}>
          <Undo2 size={12} aria-hidden="true" />
          Desfazer {i.nome}
        </button>
      )}
    </li>
  )
}

export function RespostaAcao({ resposta, titulos, ocupado, onDesfazerRegistro, onDesfazerLote, onDispensar }: Props) {
  const dispensar = (
    <button type="button" className={`${styles.botao} ${styles.pequeno}`} onClick={onDispensar}>
      <X size={12} aria-hidden="true" />
      Dispensar
    </button>
  )

  if (resposta.tipo === 'ajuste') {
    const { estado, registro_id } = resposta.resultado
    return (
      <section className={styles.resposta} role="status" aria-label="Resultado da ação">
        <div className={styles.respostaTopo}>
          <Chip tom={estado === 'aplicado' ? 'ok' : 'neutro'}>{estado === 'aplicado' ? 'Aplicado' : 'Já estava assim'}</Chip>
          <h2 className={styles.h2}>{resposta.titulo}</h2>
          {estado === 'aplicado' && registro_id !== null && (
            <button type="button" className={styles.botao} disabled={ocupado} onClick={() => onDesfazerRegistro(registro_id)}>
              <Undo2 size={14} aria-hidden="true" />
              Desfazer
            </button>
          )}
          {dispensar}
        </div>
        <p className={styles.muted}>
          {estado === 'aplicado'
            ? 'O valor anterior fica guardado por 30 dias.'
            : 'O sistema já estava neste valor. Nada foi alterado nem registrado.'}
        </p>
      </section>
    )
  }

  if (resposta.tipo === 'perfil') {
    const r = resposta.resultado
    const falhou = perfilTeveFalha(r)
    return (
      <section className={styles.resposta} role="status" aria-label="Resultado da ação">
        <div className={styles.respostaTopo}>
          <h2 className={styles.h2}>Perfil {resposta.titulo}: {falhou ? 'concluído com falha' : 'concluído'}</h2>
          {podeDesfazerPerfil(r) && (
            <button type="button" className={styles.botao} disabled={ocupado} onClick={() => onDesfazerLote(r.lote_id)}>
              <Undo2 size={14} aria-hidden="true" />
              Desfazer o perfil
            </button>
          )}
          {dispensar}
        </div>
        <ul className={styles.itensPainel}>
          {r.itens.map((i, n) => (
            <li key={n}>
              <Chip tom={i.estado === 'falhou' ? 'critico' : i.estado === 'aplicado' ? 'ok' : 'neutro'}>{TEXTO_ITEM_PERFIL[i.estado]}</Chip>
              <span>{i.item.tipo === 'ajuste' ? (titulos[i.item.ajuste] ?? i.item.ajuste) : 'Apps de inicialização'}</span>
              {i.motivo && <span className={styles.muted}>{i.motivo}</span>}
            </li>
          ))}
        </ul>
        {r.inicializacao && <ContagemApps r={r.inicializacao} />}
        {falhou && (
          <p className={styles.muted}>
            Um item falhou. Ele pode ter ficado alterado: &quot;Desfazer o perfil&quot; devolve tudo que este perfil mexeu.
          </p>
        )}
      </section>
    )
  }

  if (resposta.tipo === 'inicializacao') {
    const r = resposta.resultado
    const aplicados = r.itens.filter(i => i.estado === 'aplicado').length
    const podeDesfazer = r.itens.some(i => i.estado === 'aplicado' || i.estado === 'falhou')
    return (
      <section className={styles.resposta} role="status" aria-label="Resultado da ação">
        <div className={styles.respostaTopo}>
          <h2 className={styles.h2}>Apps de inicialização: {aplicados} {aplicados === 1 ? 'mudança aplicada' : 'mudanças aplicadas'}</h2>
          {podeDesfazer && (
            <button type="button" className={styles.botao} disabled={ocupado} onClick={() => onDesfazerLote(r.lote_id)}>
              <Undo2 size={14} aria-hidden="true" />
              Desfazer tudo
            </button>
          )}
          {dispensar}
        </div>
        <ContagemApps r={r} />
        <ul className={styles.itensPainel}>
          {r.itens.map(i => (
            <Item key={i.id} i={i} ocupado={ocupado} onDesfazer={onDesfazerRegistro} />
          ))}
        </ul>
        <p className={styles.muted}>Os programas continuam instalados; nada foi apagado. O valor anterior fica guardado por 30 dias.</p>
      </section>
    )
  }

  const { desfeitos, falhas, apps_ativos } = resposta.resultado
  return (
    <section className={styles.resposta} role="status" aria-label="Resultado da ação">
      <div className={styles.respostaTopo}>
        <Chip tom={falhas.length > 0 ? 'aviso' : 'ok'}>{falhas.length > 0 ? 'Desfeito em parte' : 'Desfeito'}</Chip>
        <h2 className={styles.h2}>{desfeitos} {desfeitos === 1 ? 'item devolvido' : 'itens devolvidos'} ao valor anterior</h2>
        {dispensar}
      </div>
      {apps_ativos !== null && <p className={styles.muted}>Apps ativos na inicialização agora: {apps_ativos}.</p>}
      {falhas.length > 0 && (
        <ul className={styles.falhas}>
          {falhas.map(f => (
            <li key={f.alvo}>
              <strong>{titulos[f.alvo] ?? f.alvo}:</strong> {f.motivo}
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}
