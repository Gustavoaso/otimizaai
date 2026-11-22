import { useState, useEffect } from 'react'
import { Sun, Moon } from 'lucide-react'
import styles from './Header.module.css'

interface HeaderProps {
  title: string
  lastUpdate: Date | null
}

function formatarHora(data: Date): string {
  return data.toLocaleTimeString('pt-BR', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  })
}

export function Header({ title, lastUpdate }: HeaderProps) {
  const [temaEscuro, setTemaEscuro] = useState(true)

  useEffect(() => {
    // Aplica o atributo de tema no elemento raiz
    document.documentElement.setAttribute('data-theme', temaEscuro ? 'dark' : 'light')
  }, [temaEscuro])

  return (
    <header className={styles.header}>
      <h1 className={styles.titulo}>{title}</h1>

      <div className={styles.acoes}>
        {lastUpdate && (
          <span className={styles.timestamp} aria-label="Última atualização">
            {formatarHora(lastUpdate)}
          </span>
        )}

        <button
          className={styles.botaoTema}
          onClick={() => setTemaEscuro(prev => !prev)}
          aria-label={temaEscuro ? 'Alternar para tema claro' : 'Alternar para tema escuro'}
        >
          {temaEscuro ? <Sun size={16} strokeWidth={1.5} /> : <Moon size={16} strokeWidth={1.5} />}
        </button>
      </div>
    </header>
  )
}
