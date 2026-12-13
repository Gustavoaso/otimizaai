// Dados fictícios da Limpeza e respostas dos commands do Rust, para os testes de tela e de hook
import type {
  ConfigAutomatica,
  ItemPlano,
  Plano,
  RegistroLimpeza,
  ResultadoDesfazer,
  ResultadoLimpeza,
} from '../hooks/limpeza'

function item(id: number, nome: string, bytes: number, categoria: ItemPlano['categoria'], alta: boolean): ItemPlano {
  return {
    id,
    caminho: `C:\\Users\\demo\\Pasta\\${nome}`,
    nome,
    tipo: 'arquivo',
    bytes,
    categoria,
    motivo: alta ? 'Motivo de confiança alta' : 'Motivo de confiança média',
    confianca: alta ? 'alta' : 'media',
    pre_marcado: alta,
  }
}

export const PLANO: Plano = {
  gerado_em: 1_765_000_000,
  itens: [
    item(1, 'setup_4f2a.tmp', 9_000_000, 'temporarios_usuario', true),
    item(2, 'installer_log_0412.txt', 1_000_000, 'temporarios_usuario', true),
    item(3, 'data_3', 24_000_000, 'cache_navegador', true),
    item(4, 'setup_launcher.exe', 480_000_000, 'instaladores', false),
    item(5, 'obs-installer.exe', 96_000_000, 'instaladores', false),
    item(6, 'arquivo_na_lixeira.tmp', 300_000_000, 'lixeira_sistema', false),
  ],
  bytes_alta: 34_000_000,
  bytes_total: 910_000_000,
}

export const PLANO_VAZIO: Plano = { gerado_em: 1_765_000_000, itens: [], bytes_alta: 0, bytes_total: 0 }

export const RESULTADO_MOVER: ResultadoLimpeza = {
  limpeza_id: 7,
  quantidade: 2,
  bytes: 33_000_000,
  pulados: [{ id: 3, caminho: 'C:\\Users\\demo\\Pasta\\data_3', motivo: 'Em uso por outro programa' }],
  resumo: '33 MB movidos para a lixeira; 1 item pulado.',
}

export const RESULTADO_APAGAR: ResultadoLimpeza = {
  limpeza_id: 8,
  quantidade: 1,
  bytes: 300_000_000,
  pulados: [],
  resumo: '300 MB apagados de vez.',
}

export const RESULTADO_DESFAZER: ResultadoDesfazer = {
  limpeza_id: 7,
  restaurados: 1,
  bytes: 9_000_000,
  avisos: [{ caminho: 'C:\\Users\\demo\\Pasta\\setup_4f2a.tmp', motivo: 'Já existe um arquivo nesse caminho; não foi sobrescrito' }],
  indisponiveis: 0,
  resumo: '1 item restaurado; 1 continua na lixeira.',
}

export const HISTORICO: RegistroLimpeza[] = [
  {
    id: 7,
    criada_em: 1_765_000_000,
    tipo: 'limpeza',
    estado: 'concluida',
    itens: [
      { id: 1, caminho: 'C:\\Users\\demo\\Pasta\\a.tmp', tipo: 'arquivo', bytes: 9_000_000, modificado_em: 1, categoria: 'temporarios_usuario', estado: 'na_lixeira', motivo: null },
      { id: 2, caminho: 'C:\\Users\\demo\\Pasta\\b.tmp', tipo: 'arquivo', bytes: 2_000_000, modificado_em: 1, categoria: 'temporarios_usuario', estado: 'pulado', motivo: 'Sem permissão de acesso' },
    ],
    bytes_na_lixeira: 9_000_000,
    pode_desfazer: true,
  },
  {
    id: 6,
    criada_em: 1_764_000_000,
    tipo: 'limpeza',
    estado: 'desfeita',
    itens: [
      { id: 9, caminho: 'C:\\Users\\demo\\Pasta\\c.tmp', tipo: 'arquivo', bytes: 5_000_000, modificado_em: 1, categoria: 'logs', estado: 'restaurado', motivo: null },
    ],
    bytes_na_lixeira: 0,
    pode_desfazer: false,
  },
]

export const CONFIG_PADRAO: ConfigAutomatica = { ativa: false, modo: 'so_aviso', limite_mb: 1_000 }

type Respostas = Record<string, unknown>

/** Responde como o backend; valor `Error` ou texto em `erros` vira rejeição (o Rust devolve texto) */
export function responderLimpeza(trocas: Respostas = {}, erros: Record<string, string> = {}) {
  const base: Respostas = {
    gerar_plano_limpeza: PLANO,
    executar_limpeza: RESULTADO_MOVER,
    apagar_de_vez_limpeza: RESULTADO_APAGAR,
    desfazer_limpeza: RESULTADO_DESFAZER,
    get_historico_limpeza: [],
    get_config_limpeza_automatica: CONFIG_PADRAO,
    verificar_aviso_limpeza: null,
  }
  const respostas = { ...base, ...trocas }
  return async (comando: string, argumentos?: unknown): Promise<unknown> => {
    const erro = erros[comando]
    if (erro !== undefined) throw erro
    if (comando === 'salvar_config_limpeza_automatica') return (argumentos as { config: ConfigAutomatica }).config
    return respostas[comando]
  }
}
