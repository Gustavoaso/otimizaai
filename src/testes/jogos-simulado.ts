// Dados fictícios do "Vai rodar?" e respostas dos commands do Rust, para os testes de tela
import type { Avaliacao, Criterio, JogoResumo, PlacaCatalogo, ResultadoBusca } from '../hooks/jogos'

export const ORBITAL: JogoResumo = { id: 'orbital', nome: 'Orbital Frontier', steam_app_id: 111, genero: 'Ação e ficção científica', ano: 2024 }
export const VALE: JogoResumo = { id: 'vale', nome: 'Vale das Sombras', steam_app_id: null, genero: 'RPG', ano: 2023 }
export const TITAN: JogoResumo = { id: 'titan', nome: 'Titan Siege 2', steam_app_id: 333, genero: 'Estratégia', ano: 2025 }

export const TODOS: ResultadoBusca = { jogos: [ORBITAL, VALE, TITAN], parecidos: [] }

export const PLACAS: PlacaCatalogo[] = [
  { id: 'geforce-rtx-4070', nome: 'GeForce RTX 4070', fabricante: 'NVIDIA', nivel: 8, vram_gb: 12 },
  { id: 'radeon-rx-580', nome: 'Radeon RX 580', fabricante: 'AMD', nivel: 5, vram_gb: 8 },
]

function c(id: Criterio['id'], rotulo: string, seu: string | null, resultado: Criterio['resultado'], detalhe: string | null = null): Criterio {
  return { id, rotulo, seu_pc: seu, detalhe, minimo: 'min ' + rotulo, recomendado: 'rec ' + rotulo, resultado }
}

const OK = 'atende_recomendado'

export function avaliacao(jogo: JogoResumo, trocas: Partial<Avaliacao> = {}): Avaliacao {
  return {
    jogo,
    veredito: 'roda',
    resumo: 'Os 6 critérios atendem o recomendado.',
    criterios: [
      c('cpu', 'CPU', 'Ryzen 7 7800X3D', OK, 'nível 9 de 10'),
      c('gpu', 'GPU', 'RTX 4070', OK, 'nível 8 de 10'),
      c('vram', 'VRAM', '12 GB', OK),
      c('ram', 'RAM', '32 GB', OK),
      c('disco', 'Disco', 'SSD · 410 GB livres', OK),
      c('so', 'SO', 'Windows 11', OK),
    ],
    faixa_fps: null,
    placa_informada: false,
    erro_leitura: null,
    erro_detalhe: null,
    ajustes: null,
    medicao_propria: null,
    o_que_mudaria: null,
    versao_catalogo: '2026.12',
    ...trocas,
  }
}

export const AVALIACAO_RODA = avaliacao(VALE)

export const AVALIACAO_AJUSTES = avaliacao(ORBITAL, {
  veredito: 'roda_com_ajustes',
  resumo: '2 critérios no mínimo: GPU e VRAM.',
  faixa_fps: { min: 40, max: 55, contexto: '1080p, ajustes médios', confianca: 'média' },
  criterios: [
    c('cpu', 'CPU', 'Ryzen 5 5600', OK, 'nível 7 de 10'),
    c('gpu', 'GPU', 'GTX 1660 Super', 'so_minimo', 'nível 5 de 10'),
    c('vram', 'VRAM', '6 GB', 'so_minimo'),
    c('ram', 'RAM', '16 GB', OK),
    c('disco', 'Disco', 'SSD · 220 GB livres', OK),
    c('so', 'SO', 'Windows 10', OK),
  ],
})

export const AVALIACAO_NAO_RODA = avaliacao(TITAN, {
  veredito: 'provavelmente_nao_roda',
  resumo: '2 critérios abaixo do mínimo: CPU e Disco.',
  o_que_mudaria: 'O que mudaria o resultado: um processador mais forte e mais espaço livre.',
  criterios: [
    c('cpu', 'CPU', 'Core i5-7200U', 'abaixo_minimo', 'nível 2 de 10'),
    c('gpu', 'GPU', 'GTX 1060', OK),
    c('vram', 'VRAM', '6 GB', OK),
    c('ram', 'RAM', '8 GB', 'so_minimo'),
    c('disco', 'Disco', 'HDD · 40 GB livres', 'abaixo_minimo'),
    c('so', 'SO', 'Windows 10', OK),
  ],
})

export const AVALIACAO_SEM_GPU = avaliacao(VALE, {
  veredito: 'nao_sei_avaliar',
  resumo: 'Não sei avaliar GPU e VRAM. Os outros 4 critérios foram lidos e comparados.',
  criterios: [
    c('cpu', 'CPU', 'Ryzen 7 9800X3D', OK),
    c('gpu', 'GPU', null, 'nao_sei_avaliar'),
    c('vram', 'VRAM', null, 'nao_sei_avaliar'),
    c('ram', 'RAM', '32 GB', OK),
    c('disco', 'Disco', 'SSD · 900 GB livres', OK),
    c('so', 'SO', 'Windows 11', OK),
  ],
})

export const AVALIACAO_ERRO_LEITURA = avaliacao(VALE, {
  veredito: 'nao_sei_avaliar',
  resumo: 'Sem leitura completa de CPU, GPU, VRAM e Disco. Nada é estimado no lugar.',
  erro_leitura: 'Não consegui ler CPU, GPU, VRAM e Disco.',
  erro_detalhe: 'A leitura demorou demais e foi cancelada.',
  criterios: [
    c('cpu', 'CPU', null, 'nao_lido'),
    c('gpu', 'GPU', null, 'nao_lido'),
    c('vram', 'VRAM', null, 'nao_lido'),
    c('ram', 'RAM', '16 GB', OK),
    c('disco', 'Disco', null, 'nao_lido'),
    c('so', 'SO', 'Windows 11', OK),
  ],
})

/** Responde os commands do "Vai rodar?"; `avaliacoes` por id do jogo */
export function responderJogos(
  avaliacoes: Record<string, Avaliacao | Error> = {},
  busca: (consulta: string) => ResultadoBusca = () => TODOS,
  detectados: string[] = [],
) {
  return async (comando: string, argumentos?: unknown): Promise<unknown> => {
    const args = argumentos as Record<string, unknown> | undefined
    if (comando === 'buscar_jogos') return busca(String(args?.consulta ?? ''))
    if (comando === 'listar_placas') return PLACAS
    if (comando === 'get_jogos_detectados') return detectados
    if (comando === 'avaliar_jogo') {
      const r = avaliacoes[String(args?.jogoId)]
      if (r instanceof Error) throw r.message
      if (!r) throw 'Jogo não encontrado no catálogo do app.'
      return r
    }
    return undefined
  }
}
