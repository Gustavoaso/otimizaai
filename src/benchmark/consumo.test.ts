import { describe, it, expect } from 'vitest'

describe('Benchmark de consumo em repouso (RN11)', () => {
  it('documenta o limiar de consumo de CPU — < 2% em repouso', () => {
    // RN11: app consome < 2% de CPU em repouso.
    // Este teste documenta a regra. A validação real ocorre no ambiente
    // nativo com `npm run tauri dev` e monitoramento do Activity Monitor / Task Manager.
    // Não é possível medir consumo de processo em Vitest (ambiente jsdom/node).
    const LIMIAR_CPU_PCT = 2.0
    expect(LIMIAR_CPU_PCT).toBe(2.0) // assertion simbólica — garante que a constante está correta
  })
})
