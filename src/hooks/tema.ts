import { createContext, useContext } from 'react'

export type EscolhaTema = 'escuro' | 'claro' | 'sistema'
export type TemaAplicado = 'escuro' | 'claro'

export const ESCOLHAS_TEMA: readonly EscolhaTema[] = ['escuro', 'claro', 'sistema']

export const comoEscolhaTema = (valor: unknown): EscolhaTema | null =>
  ESCOLHAS_TEMA.find((escolha) => escolha === valor) ?? null

// "Sistema" segue o computador; sem a informação dele vale o padrão (Escuro)
export function resolverTema(escolha: EscolhaTema, sistemaClaro: boolean): TemaAplicado {
  if (escolha === 'sistema') return sistemaClaro ? 'claro' : 'escuro'
  return escolha
}

export interface Tema {
  escolha: EscolhaTema
  aplicado: TemaAplicado
  // Devolve o texto da recusa (RN14) ou null quando deu certo
  salvar: (nova: EscolhaTema) => Promise<string | null>
}

export const ContextoTema = createContext<Tema>({
  escolha: 'escuro',
  aplicado: 'escuro',
  salvar: async () => 'O tema só pode ser guardado dentro do aplicativo.',
})

export function useTema(): Tema {
  return useContext(ContextoTema)
}
