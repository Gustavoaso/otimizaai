import type { ReactNode } from 'react'
import { CloudOff, FolderOpen, RotateCcw, ShieldAlert, TriangleAlert } from 'lucide-react'
import { useExplorar, type ErroVarredura } from '../../hooks/explorar'
import { AvisoLeitura, Cabecalho, Recusa } from './Comum'
import styles from './ExplorarDisco.module.css'

interface Descricao {
  titulo: string
  chip: string
  Icone: typeof ShieldAlert
  passos: ReactNode[]
  // Só faz sentido tentar de novo quando o usuário pode mudar algo por fora
  tentarDeNovo: boolean
}

function descrever(tipo: ErroVarredura['tipo']): Descricao {
  switch (tipo) {
    case 'sem_permissao':
      return {
        titulo: 'Sem permissão para ler esta pasta',
        chip: 'Acesso negado',
        Icone: ShieldAlert,
        tentarDeNovo: true,
        passos: [
          <>Escolha uma pasta sua, como <b>Início</b> ou <b>Downloads</b>. Não é preciso ser administrador.</>,
          <>
            Se a pasta é sua, libere o acesso: no Windows, <b>Propriedades › Segurança</b>; no macOS,{' '}
            <b>Ajustes › Privacidade e Segurança › Acesso Total ao Disco</b>.
          </>,
          <>Depois de liberar, toque em <b>Tentar de novo</b>.</>,
        ],
      }
    case 'nuvem':
      // RN23a: pasta de nuvem nunca é varrida
      return {
        titulo: 'Pasta de nuvem não é analisada',
        chip: 'Nuvem · não analisada',
        Icone: CloudOff,
        tentarDeNovo: false,
        passos: [
          <>Escolha uma pasta que fique só neste computador, como <b>Downloads</b> ou <b>Documentos</b> locais.</>,
          <>Pastas de OneDrive, iCloud, Dropbox e Google Drive ficam de fora, mesmo dentro de outra pasta.</>,
        ],
      }
    case 'inexistente':
      return {
        titulo: 'A pasta não existe mais',
        chip: 'Não encontrada',
        Icone: TriangleAlert,
        tentarDeNovo: true,
        passos: [
          <>Confira se a pasta foi movida ou se o disco continua conectado.</>,
          <>Escolha outra pasta ou tente de novo.</>,
        ],
      }
    case 'ocupado':
      return {
        titulo: 'Já existe uma varredura em andamento',
        chip: 'Em andamento',
        Icone: TriangleAlert,
        tentarDeNovo: true,
        passos: [<>Espere a varredura atual terminar ou cancele, depois toque em <b>Tentar de novo</b>.</>],
      }
    default:
      return {
        titulo: 'Não foi possível ler a pasta',
        chip: 'Falha de leitura',
        Icone: TriangleAlert,
        tentarDeNovo: true,
        passos: [<>Toque em <b>Tentar de novo</b> ou escolha outra pasta.</>],
      }
  }
}

export function ErroExplorar({ erro }: { erro: ErroVarredura }) {
  const { erroAcao, escolherPasta, analisar, abrirAjustesPrivacidade } = useExplorar()
  const { titulo, chip, Icone, passos, tentarDeNovo } = descrever(erro.tipo)

  return (
    <>
      <Cabecalho subtitulo="Não foi possível ler a pasta escolhida." />
      <Recusa texto={erroAcao} />

      <div className={styles.avisoCritico} role="alert">
        <Icone size={18} strokeWidth={1.5} aria-hidden="true" style={{ color: 'var(--crit)', marginTop: 1 }} />
        <div style={{ flex: 1 }}>
          <div className={styles.erroTitulo}>
            <h2 className={styles.h2}>{titulo}</h2>
            <span className={`${styles.chip} ${styles.chipCritico}`}>{chip}</span>
          </div>
          <div className={`${styles.muted} ${styles.erroTexto}`}>
            <span className={styles.mono}>{erro.caminho}</span>
            <br />
            {erro.mensagem}
          </div>
        </div>
      </div>

      <div className={styles.card} style={{ marginTop: 12, padding: 20 }}>
        <h2 className={styles.h2} style={{ marginBottom: 10 }}>Como resolver</h2>
        <ol className={styles.passos} style={{ listStyle: 'none' }}>
          {passos.map((passo, i) => (
            <li key={i} className={styles.passo}>
              <span className={styles.passoNumero} aria-hidden="true">{i + 1}</span>
              <span>{passo}</span>
            </li>
          ))}
        </ol>
        <div className={styles.vazioAcoes} style={{ marginTop: 16 }}>
          <button type="button" className={`${styles.botao} ${styles.primario}`} onClick={() => void escolherPasta()}>
            <FolderOpen size={16} strokeWidth={1.5} aria-hidden="true" />
            Escolher outra pasta
          </button>
          {tentarDeNovo && (
            <button type="button" className={styles.botao} onClick={() => void analisar(erro.caminho)}>
              <RotateCcw size={15} strokeWidth={1.5} aria-hidden="true" />
              Tentar de novo
            </button>
          )}
          {erro.tipo === 'sem_permissao' && (
            <button type="button" className={styles.botao} onClick={() => void abrirAjustesPrivacidade()}>
              Abrir ajustes de privacidade
            </button>
          )}
        </div>
      </div>

      <AvisoLeitura />
    </>
  )
}
