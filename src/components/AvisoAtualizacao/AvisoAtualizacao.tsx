import { useState } from 'react'
import { useAtualizacao } from '../../hooks/atualizacao'
import styles from './AvisoAtualizacao.module.css'

// Pergunta única da primeira abertura (RN29.2): a checagem automática só liga com o "sim" do usuário
export function AvisoAtualizacao() {
  const { suportado, config, definirAutomatica } = useAtualizacao()
  const [erro, setErro] = useState<string | null>(null)

  if (suportado !== true || config === null || config.respondido) return null

  async function responder(valor: boolean) {
    setErro(await definirAutomatica(valor))
  }

  return (
    <div role="region" aria-label="Atualizações automáticas" className={styles.aviso}>
      <p className={styles.texto}>
        <strong>Verificar atualizações automaticamente?</strong> O app consulta só o número da versão no GitHub (o GitHub vê o
        seu IP), ao abrir e a cada 6 horas. Nada é baixado nem instalado sem o seu clique. Dá para mudar em Configurações.
      </p>
      <div className={styles.botoes}>
        <button type="button" className={styles.primario} onClick={() => void responder(true)}>
          Ativar
        </button>
        <button type="button" className={styles.botao} onClick={() => void responder(false)}>
          Agora não
        </button>
      </div>
      {erro && <p role="alert" className={styles.erro}>{erro}</p>}
    </div>
  )
}
