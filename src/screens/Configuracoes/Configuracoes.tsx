import { useState, type FormEvent } from 'react'
import { Check, Monitor, Moon, Sun } from 'lucide-react'
import { useLimiares } from '../../hooks/limiares'
import { ESCOLHAS_TEMA, useTema, type EscolhaTema } from '../../hooks/tema'
import {
  AVISO_FIXO,
  CHAVES_LIMIAR,
  FAIXAS_CRITICO,
  ROTULOS_LIMIAR,
  unidadeDe,
  validarCritico,
  type ChaveLimiar,
  type Criticos,
} from '../../components/Detalhe/regras-detalhe'
import { SecaoAtualizacoes } from './SecaoAtualizacoes'
import styles from './Configuracoes.module.css'

const OPCOES_TEMA: Record<EscolhaTema, { rotulo: string; Icone: typeof Sun }> = {
  escuro: { rotulo: 'Escuro', Icone: Moon },
  claro: { rotulo: 'Claro', Icone: Sun },
  sistema: { rotulo: 'Sistema', Icone: Monitor },
}

type Rascunho = Record<ChaveLimiar, string>

const comoTexto = (criticos: Criticos): Rascunho =>
  Object.fromEntries(CHAVES_LIMIAR.map((chave) => [chave, String(criticos[chave])])) as Rascunho

// Campo vazio ou com letras vira NaN, que a validação recusa com o motivo
const comoNumero = (texto: string) => (texto.trim() === '' ? Number.NaN : Number(texto))

export function Configuracoes() {
  const { criticos, salvar, restaurar } = useLimiares()
  const [rascunho, setRascunho] = useState<Rascunho>(comoTexto(criticos))
  const [erros, setErros] = useState<string[]>([])
  const [aviso, setAviso] = useState<string | null>(null)
  const { escolha, salvar: salvarTema } = useTema()
  const [erroTema, setErroTema] = useState<string | null>(null)

  // O que está valendo manda: depois de abrir, salvar ou restaurar, os campos mostram o valor guardado
  const [vistos, setVistos] = useState(criticos)
  if (vistos !== criticos) {
    setVistos(criticos)
    setRascunho(comoTexto(criticos))
  }

  async function aoSalvar(evento: FormEvent) {
    evento.preventDefault()
    setAviso(null)
    const novos = {} as Criticos
    const recusas: string[] = []
    for (const chave of CHAVES_LIMIAR) {
      novos[chave] = comoNumero(rascunho[chave])
      const recusa = validarCritico(chave, novos[chave])
      if (recusa) recusas.push(recusa)
    }
    if (recusas.length === 0) {
      const falha = await salvar(novos)
      if (falha) recusas.push(falha)
      else setAviso('Limites salvos. Já valem para a tela e para as notificações.')
    }
    setErros(recusas)
  }

  async function aoRestaurar() {
    const falha = await restaurar()
    setErros(falha ? [falha] : [])
    setAviso(falha ? null : 'Limites restaurados para o padrão.')
  }

  async function aoEscolherTema(nova: EscolhaTema) {
    setErroTema(await salvarTema(nova))
  }

  return (
    <div className={styles.configuracoes}>
      <section className={styles.secao}>
        <h2 className={styles.titulo}>Aparência</h2>
        <p className={styles.descricao}>
          Sistema segue o tema do computador. A barra lateral e o card do Health Score ficam escuros em qualquer tema.
        </p>
        <div role="radiogroup" aria-label="Tema" className={styles.segmentos}>
          {ESCOLHAS_TEMA.map((opcao) => {
            const { rotulo, Icone } = OPCOES_TEMA[opcao]
            const ativo = opcao === escolha
            return (
              <button
                key={opcao}
                type="button"
                role="radio"
                aria-checked={ativo}
                className={`${styles.segmento} ${ativo ? styles.segmentoAtivo : ''}`}
                onClick={() => aoEscolherTema(opcao)}
              >
                <Icone size={16} strokeWidth={1.5} aria-hidden="true" />
                {rotulo}
                {ativo && <Check size={14} strokeWidth={2} aria-hidden="true" />}
              </button>
            )
          })}
        </div>
        {erroTema && (
          <p role="alert" className={styles.erros}>
            <span aria-hidden="true">⚠</span> {erroTema}
          </p>
        )}
      </section>

      <section className={styles.secao}>
        <h2 className={styles.titulo}>Limiares de alerta</h2>
        <p className={styles.nota}>Só o limite Crítico é editável</p>
        <p className={styles.descricao}>
          O limite de Atenção é fixo e o Crítico precisa ser maior que ele. O Crítico muda o estado nas telas e a
          notificação; o Health Score não muda.
        </p>

        <form onSubmit={aoSalvar} noValidate className={styles.formulario}>
          <table className={styles.tabela}>
            <thead>
              <tr>
                <th className={styles.th}>Métrica</th>
                <th className={styles.th}>Atenção (fixo)</th>
                <th className={styles.th}>Crítico</th>
              </tr>
            </thead>
            <tbody>
              {CHAVES_LIMIAR.map((chave) => {
                const u = unidadeDe(chave)
                const [min, max] = FAIXAS_CRITICO[chave]
                return (
                  <tr key={chave} className={styles.tr}>
                    <td className={styles.td}>{ROTULOS_LIMIAR[chave]}</td>
                    <td className={`${styles.td} ${styles.tdWarn}`}>
                      {AVISO_FIXO[chave]} {u}
                    </td>
                    <td className={`${styles.td} ${styles.tdCrit}`}>
                      <input
                        className={styles.campo}
                        type="number"
                        inputMode="numeric"
                        min={min}
                        max={max}
                        step={1}
                        aria-label={`Limite crítico de ${ROTULOS_LIMIAR[chave]}`}
                        value={rascunho[chave]}
                        onChange={(e) => setRascunho({ ...rascunho, [chave]: e.target.value })}
                      />{' '}
                      {u} <span className={styles.faixa}>(de {min} a {max})</span>
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>

          {erros.length > 0 && (
            <ul role="alert" className={styles.erros}>
              {erros.map((erro) => (
                <li key={erro}>
                  <span aria-hidden="true">⚠</span> {erro}
                </li>
              ))}
            </ul>
          )}
          {aviso && (
            <p role="status" className={styles.sucesso}>
              <span aria-hidden="true">✓</span> {aviso}
            </p>
          )}

          <div className={styles.botoes}>
            <button type="submit" className={styles.botaoPrimario}>
              Salvar limites
            </button>
            <button type="button" className={styles.botao} onClick={aoRestaurar}>
              Restaurar padrão
            </button>
          </div>
        </form>
      </section>

      <SecaoAtualizacoes />

      <section className={styles.secao}>
        <h2 className={styles.titulo}>Rede</h2>
        <p className={styles.descricao}>
          A rede sempre recebe score 100 nesta versão — limiares de largura de banda serão configuráveis na Fase 2.
        </p>
      </section>
    </div>
  )
}
