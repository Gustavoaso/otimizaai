import { AlertTriangle, Check, Copy, ExternalLink, Cpu, Eye, Monitor, RefreshCw, ShieldAlert, ShieldCheck, ShieldQuestionMark } from 'lucide-react'
import { useState } from 'react'
import { openUrl } from '@tauri-apps/plugin-opener'
import { formatarDataDriver, linkSeguro, podeAbrirNoNavegador, type DriverVisivel, type LinkOficial } from '../../hooks/drivers'
import { useDrivers } from '../../hooks/useDrivers'
import { Chip } from './Chips'
import { BarraIndeterminada } from '../../components/Progresso/BarraIndeterminada'
import styles from './Otimizacoes.module.css'

const AVISO = 'Mostra o que está instalado. O app não baixa nem instala drivers.'

function Assinatura({ assinado }: { assinado: boolean | null }) {
  if (assinado === true) return <Chip tom="ok" icone={<ShieldCheck size={12} aria-hidden="true" />}>Assinado</Chip>
  if (assinado === false) return <Chip tom="aviso" icone={<ShieldAlert size={12} aria-hidden="true" />}>Não assinado</Chip>
  return <Chip tom="neutro" icone={<ShieldQuestionMark size={12} aria-hidden="true" />}>Não informado</Chip>
}

const FORA_DA_LISTA = 'Este endereço não está na lista de páginas oficiais, então o app não o abre. Use Copiar endereço.'
const FALHOU_ABRIR = 'Não foi possível abrir o navegador. Use Copiar endereço e cole no navegador.'

/** Mostra o endereço como texto, abre no navegador (só domínio da lista fechada, D-058) e deixa copiar */
function EnderecoOficial({ link }: { link: LinkOficial }) {
  const [copiado, setCopiado] = useState<'nao' | 'sim' | 'falhou'>('nao')
  const [aviso, setAviso] = useState<string | null>(null)
  async function abrir() {
    setAviso(null)
    if (!podeAbrirNoNavegador(link.url)) {
      setAviso(FORA_DA_LISTA)
      return
    }
    try {
      await openUrl(link.url)
    } catch {
      setAviso(FALHOU_ABRIR)
    }
  }
  async function copiar() {
    try {
      await navigator.clipboard.writeText(link.url)
      setCopiado('sim')
    } catch {
      setCopiado('falhou')
    }
  }
  return (
    <div className={styles.enderecoOficial}>
      <span>{link.rotulo}<span className={styles.mono}> · {link.dominio}</span></span>
      <span className={`${styles.mono} ${styles.enderecoTexto}`}>{link.url}</span>
      <button type="button" className={styles.botao} onClick={abrir}>
        <ExternalLink size={12} aria-hidden="true" />
        Abrir no navegador
      </button>
      <button type="button" className={styles.botao} onClick={copiar}>
        <Copy size={12} aria-hidden="true" />
        Copiar endereço
      </button>
      <span role="status" className={styles.muted}>
        {copiado === 'sim' && 'Copiado'}
        {copiado === 'falhou' && 'Não foi possível copiar. Selecione o endereço acima.'}
      </span>
      {aviso && (
        <span role="alert" className={styles.muted}>
          <AlertTriangle size={12} aria-hidden="true" /> {aviso}
        </span>
      )}
    </div>
  )
}

function Linha({ driver }: { driver: DriverVisivel }) {
  const link = linkSeguro(driver.link)
  return (
    <tr>
      <td>
        <div className={styles.nomeProcesso}>{driver.nome}</div>
        <div className={styles.muted}>{driver.fabricante ?? 'Fabricante não informado'}</div>
        {link && <EnderecoOficial link={link} />}
      </td>
      <td className={styles.mono}>{driver.versao}</td>
      <td className={styles.mono}>{formatarDataDriver(driver.data)}</td>
      <td>
        <Assinatura assinado={driver.assinado} />
      </td>
    </tr>
  )
}

/** Drivers instalados, só leitura (RN24c.1). Lê quando a seção aparece */
export function SecaoDrivers() {
  const { carga, recarregar } = useDrivers()
  const dados = carga.tipo === 'pronto' ? carga.dados : null
  const lido = dados?.estado === 'lido' ? dados.drivers : null

  let corpo
  if (carga.tipo === 'carregando') {
    corpo = (
      <div role="status" className={styles.driversEstado}>
        <BarraIndeterminada />
        <span className={styles.muted}>Lendo os drivers instalados...</span>
      </div>
    )
  } else if (carga.tipo === 'erro' || dados?.estado === 'erro') {
    const motivo = carga.tipo === 'erro' ? carga.mensagem : dados?.estado === 'erro' ? dados.motivo : ''
    const termo = dados?.estado === 'erro' ? dados.termo : null
    corpo = (
      <div role="alert" className={styles.driversEstado}>
        <b>Não foi possível ler os drivers</b>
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
        <span className={styles.muted}>Drivers, DNS e arquivo de paginação não aparecem neste sistema.</span>
      </div>
    )
  } else if (lido && lido.length === 0) {
    corpo = (
      <div className={styles.driversEstado}>
        <b>Nenhum driver listado</b>
        <span className={styles.muted}>O Windows não devolveu driver com versão e data legíveis. Isto não é erro de leitura: a consulta funcionou e voltou vazia.</span>
        <button type="button" className={styles.botao} onClick={recarregar}>
          <RefreshCw size={14} aria-hidden="true" />
          Ler de novo
        </button>
      </div>
    )
  } else if (lido) {
    corpo = (
      <>
        <table className={styles.tabelaDrivers}>
          <thead>
            <tr>
              <th scope="col">Dispositivo e fabricante</th>
              <th scope="col">Versão</th>
              <th scope="col">Data</th>
              <th scope="col">Assinatura</th>
            </tr>
          </thead>
          <tbody>
            {lido.map(d => (
              <Linha key={`${d.nome}|${d.versao}`} driver={d} />
            ))}
          </tbody>
        </table>
        <p className={styles.muted} style={{ padding: '10px 16px 14px' }}>
          O app abre a página oficial no navegador; você baixa e instala por conta própria. Confira versão e data lá antes de instalar por conta própria. Leitura sem administrador.
        </p>
      </>
    )
  }

  return (
    <section aria-labelledby="drivers-titulo">
      <div className={styles.lista} style={{ marginTop: 20 }}>
        <div style={{ padding: '14px 16px 4px' }}>
          <div className={styles.cabecalhoCard}>
            <Cpu size={16} aria-hidden="true" />
            <h2 id="drivers-titulo" className={styles.h2}>Drivers</h2>
            <span style={{ marginLeft: 'auto' }} className={styles.chips}>
              {dados?.estado === 'so_windows' ? (
                <Chip tom="neutro" icone={<Monitor size={13} aria-hidden="true" />}>Só no Windows</Chip>
              ) : (
                <Chip tom="neutro" icone={<Eye size={13} aria-hidden="true" />}>Só leitura</Chip>
              )}
              {lido && lido.length > 0 && <Chip tom="ok" icone={<Check size={12} aria-hidden="true" />}>{lido.length} lidos</Chip>}
            </span>
          </div>
          <p className={styles.muted} style={{ marginTop: 4 }}>{AVISO}</p>
        </div>
        {corpo}
      </div>
    </section>
  )
}
