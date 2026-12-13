import { useExplorar } from '../../hooks/explorar'
import { EscolherPasta } from './EscolherPasta'
import { ErroExplorar } from './ErroExplorar'
import { Resultado } from './Resultado'
import { Varrendo } from './Varrendo'
import styles from './ExplorarDisco.module.css'

export function ExplorarDisco() {
  const { fase } = useExplorar()

  return (
    <div className={styles.pagina}>
      {fase.tipo === 'inicio' && <EscolherPasta />}
      {fase.tipo === 'varrendo' && <Varrendo caminho={fase.caminho} />}
      {fase.tipo === 'resultado' && <Resultado />}
      {fase.tipo === 'erro' && <ErroExplorar erro={fase.erro} />}
    </div>
  )
}
