import { useState } from 'react'
import { CircleCheck, Lock, Radar } from 'lucide-react'
import { textoErroSensores, useSensores } from '../../hooks/sensores'
import { usePlataforma } from '../../hooks/usePlataforma'
import styles from './ListaComponentes.module.css'

// Rodapé da lista "Componentes" (mockup R2, .fx): botão "Ativar leitura de sensores" e a nota "Pede permissão
// ao sistema. Nada é alterado." Só no Windows (RN30). O clique abre o aviso do driver; o UAC só vem depois do "Continuar".
export function BotaoSensores() {
  const plataforma = usePlataforma()
  const { estado, ativar, desativar } = useSensores()
  const [confirmando, setConfirmando] = useState(false)

  if (plataforma !== 'windows') return null

  if (confirmando && estado.estado !== 'ativo') {
    return (
      <div className={styles.fx}>
        <div role="alertdialog" aria-label="Ativar leitura de sensores" className={styles.aviso}>
          <p>
            <b>Um driver de sensores será carregado.</b> Para ler a temperatura da CPU, o programa auxiliar carrega um driver do
            LibreHardwareMonitor no Windows. O Windows vai pedir permissão de administrador (UAC). O app só lê; nada é alterado, e você
            desativa quando quiser.
          </p>
          <div className={styles.acoes}>
            <button
              type="button"
              className={styles.btn}
              onClick={() => {
                setConfirmando(false)
                void ativar()
              }}
            >
              Continuar e pedir permissão
            </button>
            <button type="button" className={`${styles.btn} ${styles.btnSec}`} onClick={() => setConfirmando(false)}>
              Cancelar
            </button>
          </div>
        </div>
      </div>
    )
  }

  if (estado.estado === 'ativo') {
    return (
      <div className={styles.fx}>
        <p className={styles.note} role="status">
          <CircleCheck size={13} strokeWidth={1.9} aria-hidden="true" />
          <span>Leitura de sensores ativa. O app só lê; desative quando quiser.</span>
        </p>
        <button type="button" className={styles.btn} onClick={() => void desativar()}>
          <Radar size={16} strokeWidth={1.9} aria-hidden="true" />
          Desativar leitura de sensores
        </button>
      </div>
    )
  }

  const aguardando = estado.estado === 'aguardando_uac'
  return (
    <div className={styles.fx}>
      <button type="button" className={styles.btn} disabled={aguardando} onClick={() => setConfirmando(true)}>
        <Radar size={16} strokeWidth={1.9} aria-hidden="true" />
        {aguardando ? 'Aguardando a permissão do Windows…' : 'Ativar leitura de sensores'}
      </button>
      {estado.estado === 'recusado' && (
        <p className={styles.note} role="status">
          <Lock size={13} strokeWidth={1.9} aria-hidden="true" />
          <span>Permissão recusada. Nada mudou.</span>
        </p>
      )}
      {estado.estado === 'erro' && (
        <p className={styles.note} role="status">
          <Lock size={13} strokeWidth={1.9} aria-hidden="true" />
          <span>Não foi possível ativar: {textoErroSensores(estado.motivo)}</span>
        </p>
      )}
      {estado.estado !== 'recusado' && estado.estado !== 'erro' && (
        <p className={`${styles.note} ${styles.padrao}`}>
          <Lock size={13} strokeWidth={1.9} aria-hidden="true" />
          <span>Pede permissão ao sistema. Nada é alterado.</span>
        </p>
      )}
    </div>
  )
}
