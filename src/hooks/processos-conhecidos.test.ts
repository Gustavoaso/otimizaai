import { describe, it, expect } from 'vitest'
import { DESCRICAO_DESCONHECIDO, TEXTO_SELO, descreverProcesso } from './processos-conhecidos'

describe('descreverProcesso', () => {
  it('acha pelo nome sem .exe e sem diferença de maiúsculas', () => {
    expect(descreverProcesso('chrome.exe').selo).toBe('seguro')
    expect(descreverProcesso('Chrome.EXE')).toEqual(descreverProcesso('chrome'))
  })

  it('apps de Mac: "Google Chrome Helper (Renderer)" cai em Google Chrome', () => {
    expect(descreverProcesso('Google Chrome Helper (Renderer)')).toEqual(descreverProcesso('Google Chrome'))
  })

  it('marca cuidado onde encerrar tem efeito grande', () => {
    expect(descreverProcesso('explorer.exe').selo).toBe('cuidado')
    expect(descreverProcesso('svchost.exe').selo).toBe('cuidado')
    expect(descreverProcesso('onedrive.exe').selo).toBe('cuidado')
  })

  it('desconhecido, vazio, nulo e nome de protótipo recusam com o texto de não saber', () => {
    for (const nome of ['programa-estranho.exe', '', null, undefined, 'constructor', '__proto__', 'toString']) {
      expect(descreverProcesso(nome as string)).toBe(DESCRICAO_DESCONHECIDO)
    }
    expect(DESCRICAO_DESCONHECIDO.descricao).toBe('Não sei o que é: não encerre se não souber.')
    expect(TEXTO_SELO.desconhecido).toBe('Não sei, não apague')
  })
})
