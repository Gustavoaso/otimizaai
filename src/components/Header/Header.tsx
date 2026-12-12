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
  return (
    <header className={styles.header}>
      <h1 className={styles.titulo}>{title}</h1>

      <div className={styles.acoes}>
        <span className={styles.timestamp} aria-label="Última atualização">
          {lastUpdate ? formatarHora(lastUpdate) : 'Sem leitura'}
        </span>
      </div>
    </header>
  )
}
