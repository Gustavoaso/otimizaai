import { createContext, useContext } from 'react'
import {
  CRITICO_PADRAO,
  montarLimiares,
  type ChaveLimiar,
  type Criticos,
  type Limiar,
} from '../components/Detalhe/regras-detalhe'

export interface Limiares {
  criticos: Criticos
  // Warn fixo + Crit em vigor, no formato que `nivelDe` espera
  limiares: Record<ChaveLimiar, Limiar>
  // Devolvem o texto da recusa (RN14) ou null quando deu certo
  salvar: (novos: Criticos) => Promise<string | null>
  restaurar: () => Promise<string | null>
}

// Sem provedor (testes de tela) valem os padrões
export const ContextoLimiares = createContext<Limiares>({
  criticos: CRITICO_PADRAO,
  limiares: montarLimiares(CRITICO_PADRAO),
  salvar: async () => 'Os limites só podem ser guardados dentro do aplicativo.',
  restaurar: async () => 'Os limites só podem ser guardados dentro do aplicativo.',
})

export function useLimiares(): Limiares {
  return useContext(ContextoLimiares)
}
