import { useState } from 'react'
import { Loader } from 'lucide-react'
import { useAvancado } from '../../hooks/useAvancado'
import { useModoMinimo } from '../../hooks/useModoMinimo'
import { useHistoricoOtimizacoes, useOtimizacoes } from '../../hooks/useOtimizacoes'
import { AbaAjustes } from './AbaAjustes'
import { AbaAvancado } from './AbaAvancado'
import { AbaHistorico } from './AbaHistorico'
import { AbaInicializacao } from './AbaInicializacao'
import { AbaModoMinimo } from './AbaModoMinimo'
import { RespostaAcao } from './RespostaAcao'
import styles from './Otimizacoes.module.css'

type Aba = 'ajustes' | 'inicializacao' | 'modo_minimo' | 'avancado' | 'historico'

const ABAS: { id: Aba; titulo: string }[] = [
  { id: 'ajustes', titulo: 'Perfis e ajustes' },
  { id: 'inicializacao', titulo: 'Apps de inicialização' },
  { id: 'modo_minimo', titulo: 'Modo mínimo' },
  { id: 'avancado', titulo: 'Avançado' },
  { id: 'historico', titulo: 'Histórico' },
]

export function Otimizacoes() {
  const o = useOtimizacoes()
  const historico = useHistoricoOtimizacoes(o.versao)
  const [aba, setAba] = useState<Aba>('ajustes')
  // O Avançado só lê o registro quando a aba abre pela primeira vez; o estado fica aqui para não se perder ao trocar de aba
  const av = useAvancado(aba === 'avancado')
  // Mesmo jeito do Avançado: lê na primeira abertura da aba (RN24d)
  const mm = useModoMinimo(aba === 'modo_minimo')
  // A trava é única no backend: enquanto o Avançado ou o Modo mínimo espera o UAC, as outras abas não pedem ação
  const ocupadoAvancado = av.esperando !== null || mm.esperando !== null

  const pronto = o.ajustes.tipo === 'pronto' ? o.ajustes.dados : null
  const titulos = Object.fromEntries((pronto?.ajustes ?? []).map(a => [a.ajuste, a.titulo]))
  const titulosPerfil = Object.fromEntries((pronto?.perfis ?? []).map(p => [p.id, p.titulo]))

  return (
    <div className={styles.pagina}>
      <div className={styles.rolagem} style={{ flex: 'none', paddingBottom: 0, overflow: 'visible' }}>
        <div className={styles.cabecalho} style={{ marginBottom: 0 }}>
          {/* O título "Otimizações" já está no cabeçalho do app (App.tsx): aqui só o subtítulo */}
          <div className={styles.muted}>
            {pronto ? `${pronto.ajustes.length} ajustes disponíveis · ` : ''}nada muda sem o seu OK.
          </div>
          <div className={styles.abas} role="tablist" aria-label="Seções das Otimizações">
            {ABAS.map(a => (
              <button
                key={a.id}
                type="button"
                role="tab"
                id={`aba-${a.id}`}
                aria-controls="painel-otimizacoes"
                aria-selected={aba === a.id}
                className={`${styles.aba} ${aba === a.id ? styles.abaAtiva : ''}`}
                onClick={() => setAba(a.id)}
              >
                {a.titulo}
              </button>
            ))}
          </div>
        </div>

        {/* Um só lugar para o aviso de erro e para o andamento, qualquer que seja a aba */}
        {o.erroAcao && (
          <p role="alert" className={`${styles.avisoCritico} ${styles.muted}`} style={{ marginTop: 12 }}>
            {o.erroAcao}
          </p>
        )}
        {o.ocupado && (
          <p role="status" className={`${styles.aviso} ${styles.muted}`} style={{ marginTop: 12 }}>
            <Loader size={14} aria-hidden="true" />
            {o.ocupado}… Não feche o app.
          </p>
        )}
        {o.resposta && !o.ocupado && (
          <div style={{ marginTop: 12 }}>
            <RespostaAcao
              resposta={o.resposta}
              titulos={titulos}
              ocupado={o.ocupado !== null}
              onDesfazerRegistro={o.desfazerRegistro}
              onDesfazerLote={o.desfazerLote}
              onDispensar={o.dispensar}
            />
          </div>
        )}
      </div>

      <div role="tabpanel" id="painel-otimizacoes" aria-labelledby={`aba-${aba}`} style={{ display: 'contents' }}>
      {aba === 'ajustes' && (
        <AbaAjustes
          carga={o.ajustes}
          inicializacao={o.inicializacao}
          ocupado={o.ocupado !== null || ocupadoAvancado}
          onAplicarAjuste={o.aplicarAjuste}
          onAplicarPerfil={o.aplicarPerfil}
          onDesfazer={o.desfazerRegistro}
          onRecarregar={o.recarregar}
        />
      )}
      {aba === 'inicializacao' && (
        <AbaInicializacao
          carga={o.inicializacao}
          mudancas={o.mudancas}
          marcas={o.marcas}
          ocupado={o.ocupado !== null || ocupadoAvancado}
          onAlternar={o.alternarApp}
          onLimpar={o.limparMarcas}
          onAplicar={o.aplicarInicializacao}
          onRecarregar={o.recarregar}
        />
      )}
      {aba === 'modo_minimo' && (
        <AbaModoMinimo
          carga={mm.carga}
          marcados={mm.marcados}
          juntar={mm.juntar}
          plano={mm.plano}
          esperando={mm.esperando}
          resultado={mm.resultado}
          erro={mm.erro}
          ocupadoGeral={o.ocupado !== null || av.esperando !== null}
          onAlternar={mm.alternar}
          onAlternarJuntar={mm.alternarJuntar}
          onPerfil={mm.usarPerfil}
          onAplicar={mm.pedirAplicar}
          onDesfazer={mm.pedirDesfazer}
          onConfirmar={mm.confirmar}
          onCancelarPlano={mm.cancelarPlano}
          onRecarregar={mm.recarregar}
        />
      )}
      {aba === 'avancado' && (
        <AbaAvancado
          carga={av.carga}
          plano={av.plano}
          esperando={av.esperando}
          resultados={av.resultados}
          erro={av.erro}
          ocupadoGeral={o.ocupado !== null || mm.esperando !== null}
          onPedir={av.pedir}
          onConfirmar={av.confirmar}
          onCancelarPlano={av.cancelarPlano}
          onRecarregar={av.recarregar}
        />
      )}
      {aba === 'historico' && (
        <AbaHistorico carga={historico} titulos={titulos} titulosPerfil={titulosPerfil} ocupado={o.ocupado !== null || ocupadoAvancado} onDesfazerLote={o.desfazerLote} onAbrirModoMinimo={() => setAba('modo_minimo')} />
      )}
      </div>
    </div>
  )
}
