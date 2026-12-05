export const CARREGANDO = 'Carregando…'
export const INDISPONIVEL = 'Indisponível'

// Com a coleta falhando, a última leitura não pode aparecer como se fosse a atual
export function leituraAtual<T>(metrica: T | null, erro: boolean): T | null {
  return erro ? null : metrica
}

// "Carregando" só antes da primeira resposta; depois disso, sem valor é "Indisponível"
export function textoSemLeitura(respondeu: boolean, erro: boolean): string {
  return respondeu || erro ? INDISPONIVEL : CARREGANDO
}
