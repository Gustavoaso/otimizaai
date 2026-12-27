import { CircleCheck, Loader, Lock } from 'lucide-react'
import { textoErroSensores, useSensores } from '../../hooks/sensores'
import { usePlataforma } from '../../hooks/usePlataforma'
import { classeGirar } from '../../components/Progresso/BarraIndeterminada'
import styles from './ListaComponentes.module.css'

// Rodapé da lista "Componentes": só o estado da leitura de sensores com administrador (RN30, D-092). Sem botão: a
// leitura liga sozinha e não se desliga. Estado sempre em texto e ícone. Só no Windows.
export function EstadoLeituraSensores() {
  const plataforma = usePlataforma()
  const estado = useSensores()

  if (plataforma !== 'windows' || estado.estado === 'inativo') return null

  return (
    <div className={styles.fx}>
      <p className={styles.note} role="status">
        {estado.estado === 'ativo' && (
          <>
            <CircleCheck size={13} strokeWidth={1.9} aria-hidden="true" />
            <span>Leitura de sensores ligada. O app só lê.</span>
          </>
        )}
        {estado.estado === 'iniciando' && (
          <>
            <Loader size={13} strokeWidth={1.9} className={classeGirar} aria-hidden="true" />
            <span>Ligando a leitura de sensores…</span>
          </>
        )}
        {estado.estado === 'erro' && (
          <>
            <Lock size={13} strokeWidth={1.9} aria-hidden="true" />
            <span>Leitura de sensores indisponível: {textoErroSensores(estado.motivo)}</span>
          </>
        )}
      </p>
    </div>
  )
}
