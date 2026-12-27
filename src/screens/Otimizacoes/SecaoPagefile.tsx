import { AlertTriangle, Eye, HardDrive, Info, Monitor, RefreshCw } from 'lucide-react'
import { formatarGb, type PagefileVisivel } from '../../hooks/pagefile'
import { usePagefile } from '../../hooks/usePagefile'
import { Chip } from './Chips'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import styles from './Otimizacoes.module.css'

function Gerenciado({ valor }: { valor: boolean | null }) {
  if (valor === true) return <Chip tom="neutro" icone={<Info size={13} aria-hidden="true" />}>Sim, pelo sistema</Chip>
  if (valor === false) return <Chip tom="neutro" icone={<Info size={13} aria-hidden="true" />}>Não, tamanho fixo</Chip>
  return <Chip tom="neutro" icone={<Info size={13} aria-hidden="true" />}>Não informado</Chip>
}

function Numero({ rotulo, mb }: { rotulo: string; mb: number }) {
  return (
    <div className={styles.numero}>
      <span className={styles.eyebrow}>{rotulo}</span>
      <span>
        <span className={styles.numeroValor}>{formatarGb(mb)}</span> <span className={styles.muted}>GB</span>
      </span>
    </div>
  )
}

function Dados({ p }: { p: PagefileVisivel }) {
  return (
    <div style={{ padding: '14px 16px 4px', borderTop: '1px solid var(--divider)' }}>
      <div className={styles.numeros} style={{ marginTop: 0 }}>
        <Numero rotulo="Tamanho atual" mb={p.tamanho_mb} />
        <Numero rotulo="Pico de uso" mb={p.pico_mb} />
        <div className={styles.numero}>
          <span className={styles.eyebrow}>Gerenciado pelo sistema</span>
          <span><Gerenciado valor={p.gerenciado} /></span>
        </div>
      </div>
      {p.percentual_pico === null ? (
        <p className={styles.muted} style={{ marginTop: 14 }}>O Windows não informou nenhum arquivo de paginação.</p>
      ) : (
        <>
          <div className={styles.barraDns} style={{ marginTop: 14 }} aria-hidden="true"><i style={{ width: `${p.percentual_pico}%` }} /></div>
          <p className={styles.muted} style={{ marginTop: 6 }}>
            <span className={styles.mono}>{p.percentual_pico}%</span> do tamanho atual no pico desde a última inicialização do Windows.
          </p>
        </>
      )}
      <div className={`${styles.nota} ${styles.notaNeutra}`} style={{ margin: '12px 0 14px' }}>
        <Info size={13} aria-hidden="true" />
        <span>A troca de tamanho não está disponível nesta versão. O app só mostra o que o Windows informa.</span>
      </div>
    </div>
  )
}

/** Pagefile, só diagnóstico (RN24c.3). Lê quando a seção aparece; não altera nada */
export function SecaoPagefile() {
  const { carga, recarregar } = usePagefile()
  const dados = carga.tipo === 'pronto' ? carga.dados : null

  let corpo
  if (carga.tipo === 'carregando') {
    corpo = (
      <div role="status" className={styles.driversEstado}>
        <BarraIndeterminada />
        <span className={styles.muted}>Lendo o arquivo de paginação...</span>
      </div>
    )
  } else if (carga.tipo === 'erro' || dados?.estado === 'erro') {
    const motivo = carga.tipo === 'erro' ? carga.mensagem : dados?.estado === 'erro' ? dados.motivo : ''
    const termo = dados?.estado === 'erro' ? dados.termo : null
    corpo = (
      <div role="alert" className={styles.driversEstado}>
        <b>Não foi possível ler o pagefile</b>
        <Chip tom="critico" icone={<AlertTriangle size={12} aria-hidden="true" />}>Erro de leitura</Chip>
        <span className={styles.muted}>Motivo: {motivo}</span>
        {termo && <span className={`${styles.mono} ${styles.muted}`}>{termo}</span>}
        <button type="button" className={styles.botao} onClick={recarregar}>
          <RefreshCw size={14} aria-hidden="true" />
          Tentar de novo
        </button>
      </div>
    )
  } else if (dados?.estado === 'so_windows') {
    corpo = (
      <div className={styles.driversEstado}>
        <b>Só no Windows</b>
        <span className={styles.muted}>O arquivo de paginação não aparece neste sistema.</span>
      </div>
    )
  } else if (dados?.estado === 'lido') {
    corpo = <Dados p={dados.pagefile} />
  }

  return (
    <section aria-labelledby="pagefile-titulo">
      <div className={styles.lista} style={{ marginTop: 20 }}>
        <div style={{ padding: '14px 16px 10px' }}>
          <div className={styles.cabecalhoCard}>
            <HardDrive size={16} aria-hidden="true" />
            <h2 id="pagefile-titulo" className={styles.h2}>Arquivo de paginação (pagefile)</h2>
            <span style={{ marginLeft: 'auto' }} className={styles.chips}>
              {dados?.estado === 'so_windows' ? (
                <Chip tom="neutro" icone={<Monitor size={13} aria-hidden="true" />}>Só no Windows</Chip>
              ) : (
                <Chip tom="neutro" icone={<Eye size={13} aria-hidden="true" />}>Só leitura</Chip>
              )}
            </span>
          </div>
          <p className={styles.muted} style={{ marginTop: 4 }}>Diagnóstico do espaço que o Windows reserva no disco para a memória. Não altera nada.</p>
        </div>
        {corpo}
      </div>
    </section>
  )
}
