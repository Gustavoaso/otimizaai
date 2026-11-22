import styles from './Configuracoes.module.css'

interface LimiarItem {
  metrica: string
  warn: string
  crit: string
}

// PREMISSA: limiares somente leitura; edição fica para Fase 2
const LIMIARES: LimiarItem[] = [
  { metrica: 'CPU — uso', warn: '75%', crit: '90%' },
  { metrica: 'CPU — temperatura', warn: '70 °C', crit: '85 °C' },
  { metrica: 'RAM — uso', warn: '75%', crit: '90%' },
  { metrica: 'Disco — uso', warn: '80%', crit: '95%' },
]

export function Configuracoes() {
  return (
    <div className={styles.configuracoes}>
      <section className={styles.secao}>
        <h2 className={styles.titulo}>Limiares de alerta</h2>
        <p className={styles.nota}>Ajuste de limiares disponível na Fase 2</p>

        <table className={styles.tabela}>
          <thead>
            <tr>
              <th className={styles.th}>Métrica</th>
              <th className={styles.th}>Warn</th>
              <th className={styles.th}>Crit</th>
            </tr>
          </thead>
          <tbody>
            {LIMIARES.map((item) => (
              <tr key={item.metrica} className={styles.tr}>
                <td className={styles.td}>{item.metrica}</td>
                <td className={`${styles.td} ${styles.tdWarn}`}>{item.warn}</td>
                <td className={`${styles.td} ${styles.tdCrit}`}>{item.crit}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className={styles.secao}>
        <h2 className={styles.titulo}>Rede</h2>
        <p className={styles.descricao}>
          A rede sempre recebe score 100 nesta versão — limiares de largura de banda serão configuráveis na Fase 2.
        </p>
      </section>
    </div>
  )
}
