import { useState } from 'react'
import { History, Layers, Loader, Power, ShieldAlert, SlidersHorizontal } from 'lucide-react'
import { Abas, type ItemAba } from '../../components/Abas/Abas'
import { classeGirar } from '../../components/Progresso/BarraIndeterminada'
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

  // Contadores do mockup: ajustes ainda não aplicados, apps de inicialização e registros do histórico (só com dado lido e maior que 0)
  const naoAplicados = pronto ? pronto.ajustes.filter(a => !a.aplicado).length : 0
  const apps = o.inicializacao.tipo === 'pronto' ? o.inicializacao.dados.apps.length : 0
  const registros = historico.tipo === 'pronto' ? historico.dados.length : 0
  const abas: ItemAba<Aba>[] = [
    { id: 'ajustes', titulo: 'Ajustes', Icone: SlidersHorizontal, contador: naoAplicados || undefined },
    { id: 'inicializacao', titulo: 'Inicialização', Icone: Power, contador: apps || undefined },
    { id: 'modo_minimo', titulo: 'Modo mínimo', Icone: Layers },
    { id: 'avancado', titulo: 'Avançado', Icone: ShieldAlert },
    { id: 'historico', titulo: 'Histórico', Icone: History, contador: registros || undefined },
  ]
  const temAviso = Boolean(o.erroAcao || o.ocupado || o.resposta)

  return (
    <div className={styles.pagina}>
      {/* O título "Otimizações" já está no cabeçalho do app (App.tsx): aqui só o subtítulo e, numa linha própria, as abas */}
      <div className={styles.topoPagina}>
        <div className={styles.muted}>
          {pronto ? `${pronto.ajustes.length} ajustes disponíveis · ` : ''}nada muda sem o seu OK.
        </div>
      </div>
      <Abas abas={abas} ativa={aba} onEscolher={setAba} rotulo="Seções das Otimizações" painelId="painel-otimizacoes" />

      {/* Um só lugar para o aviso de erro e para o andamento, qualquer que seja a aba */}
      {temAviso && (
        <div className={styles.avisosTopo}>
          {o.erroAcao && (
            <p role="alert" className={`${styles.avisoCritico} ${styles.muted}`}>
              {o.erroAcao}
            </p>
          )}
          {o.ocupado && (
            <p role="status" className={`${styles.aviso} ${styles.muted}`}>
              <Loader size={14} className={classeGirar} aria-hidden="true" />
              {o.ocupado}… Não feche o app.
            </p>
          )}
          {o.resposta && !o.ocupado && (
            <RespostaAcao
              resposta={o.resposta}
              titulos={titulos}
              ocupado={o.ocupado !== null}
              onDesfazerRegistro={o.desfazerRegistro}
              onDesfazerLote={o.desfazerLote}
              onDispensar={o.dispensar}
            />
          )}
        </div>
      )}

      <div key={aba} role="tabpanel" id="painel-otimizacoes" aria-labelledby={`aba-${aba}`} className="mv-painel" style={{ display: 'contents' }}>
      {aba === 'ajustes' && (
        <AbaAjustes
          carga={o.ajustes}
          ocupado={o.ocupado !== null || ocupadoAvancado}
          onAplicarAjuste={o.aplicarAjuste}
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
        <AbaHistorico carga={historico} titulos={titulos} ocupado={o.ocupado !== null || ocupadoAvancado} onDesfazerLote={o.desfazerLote} onAbrirModoMinimo={() => setAba('modo_minimo')} />
      )}
      </div>
    </div>
  )
}
