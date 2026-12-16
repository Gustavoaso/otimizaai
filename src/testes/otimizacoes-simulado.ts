// Dados fictícios de Otimizações e Liberar RAM e respostas dos commands do Rust, para os testes de tela
import type {
  DiagnosticoMemoria,
  Fechamento,
  ItemAjuste,
  ListaInicializacao,
  ListaRam,
  LoteOtimizacao,
  Perfil,
  ResultadoDesfazer,
  ResultadoFechamento,
  ResultadoInicializacao,
  ResultadoPerfil,
} from '../hooks/otimizacoes'

function ajuste(id: ItemAjuste['ajuste'], titulo: string, categoria: ItemAjuste['categoria'], extra: Partial<ItemAjuste> = {}): ItemAjuste {
  return {
    ajuste: id,
    titulo,
    descricao: `Descrição de ${titulo}`,
    categoria,
    risco: 'baixo',
    fonte_ganho: 'sem_prova',
    exige_admin: false,
    aplicado: false,
    erro_leitura: null,
    registro_id: null,
    aplicado_em: null,
    ...extra,
  }
}

export const AJUSTES: ItemAjuste[] = [
  ajuste('game_dvr', 'Desligar gravação em segundo plano (Game DVR)', 'desempenho', { fonte_ganho: 'medido' }),
  ajuste('transparencia', 'Desligar efeitos de transparência', 'desempenho', { aplicado: true, registro_id: 11, aplicado_em: 1_765_000_000 - 2 * 86_400 }),
  ajuste('id_publicidade', 'ID de publicidade', 'privacidade_conforto'),
  ajuste('dicas', 'Dicas, sugestões e anúncios no menu Iniciar', 'privacidade_conforto', { erro_leitura: 'Não consegui ler a chave do registro.' }),
]

export const PERFIS: Perfil[] = [
  {
    id: 'jogo',
    titulo: 'Jogo',
    descricao: 'Máximo de quadros e menos engasgos.',
    itens: [{ tipo: 'ajuste', ajuste: 'game_dvr' }, { tipo: 'inicializacao' }],
    vazio: false,
  },
  { id: 'dia_a_dia', titulo: 'Dia a dia', descricao: 'Sistema leve para trabalho e estudo.', itens: [{ tipo: 'inicializacao' }], vazio: false },
  { id: 'privacidade', titulo: 'Privacidade', descricao: 'Menos coleta e menos propaganda.', itens: [], vazio: true },
]

export const INICIALIZACAO: ListaInicializacao = {
  ativos: 3,
  apps: [
    { id: 'Spotify', nome: 'Spotify', comando: 'Spotify.exe --autostart', origem: 'Registro do usuário', ativo: true },
    { id: 'Discord', nome: 'Discord', comando: 'Update.exe --processStart', origem: 'Registro do usuário', ativo: true },
    { id: 'OneDrive', nome: 'OneDrive', comando: 'OneDrive.exe /background', origem: 'Registro do usuário', ativo: true },
    { id: 'Teams', nome: 'Microsoft Teams', comando: 'ms-teams.exe', origem: 'Registro do usuário', ativo: false },
  ],
}

export const RESULTADO_INICIALIZACAO: ResultadoInicializacao = {
  lote_id: 21,
  antes: 3,
  depois: 1,
  itens: [
    { id: 'Spotify', nome: 'Spotify', ligar: false, estado: 'aplicado', registro_id: 31, motivo: null },
    { id: 'Discord', nome: 'Discord', ligar: false, estado: 'aplicado', registro_id: 32, motivo: null },
  ],
}

export const RESULTADO_DESFAZER: ResultadoDesfazer = { desfeitos: 2, falhas: [], apps_ativos: 3 }

export const RESULTADO_PERFIL_FALHOU: ResultadoPerfil = {
  lote_id: 40,
  inicializacao: null,
  itens: [
    { item: { tipo: 'ajuste', ajuste: 'game_dvr' }, estado: 'falhou', motivo: 'Não consegui devolver o valor; o ajuste pode ter ficado alterado.', registro_id: null },
    { item: { tipo: 'inicializacao' }, estado: 'sem_apps', motivo: null, registro_id: null },
  ],
}

export const RESULTADO_PERFIL_OK: ResultadoPerfil = {
  lote_id: 41,
  inicializacao: RESULTADO_INICIALIZACAO,
  itens: [
    { item: { tipo: 'ajuste', ajuste: 'game_dvr' }, estado: 'aplicado', motivo: null, registro_id: 51 },
    { item: { tipo: 'inicializacao' }, estado: 'aplicado', motivo: null, registro_id: null },
  ],
}

export const HISTORICO: LoteOtimizacao[] = [
  {
    id: 9,
    criado_em: 1_765_000_000,
    origem: 'perfil:jogo',
    apps_antes: 3,
    apps_depois: 2,
    pode_desfazer: true,
    itens: [{ id: 1, lote_id: 9, criado_em: 1_765_000_000, tipo: 'ajuste', alvo: 'game_dvr', estado: 'aplicado' }],
  },
]

// ---- Liberar RAM ----

export const LISTA_RAM: ListaRam = {
  gerado_em: 1_765_000_000,
  livre_bytes: 4_800_000_000,
  total_bytes: 16_000_000_000,
  elegiveis: 3,
  grupos: [
    { nome: 'chrome.exe', nome_exibicao: 'Google Chrome', exe: null, pids: [10, 11, 12], processos: 3, bytes: 2_140_000_000, protegido: null },
    { nome: 'discord.exe', nome_exibicao: 'Discord', exe: null, pids: [20], processos: 1, bytes: 812_000_000, protegido: null },
    { nome: 'teams.exe', nome_exibicao: 'Microsoft Teams', exe: null, pids: [30], processos: 1, bytes: 740_000_000, protegido: null },
    { nome: 'msmpeng.exe', nome_exibicao: 'Microsoft Defender Antivirus', exe: null, pids: [40], processos: 1, bytes: 280_000_000, protegido: 'antivirus' },
    { nome: 'otimizaai.exe', nome_exibicao: 'OtimizaAí', exe: null, pids: [50], processos: 1, bytes: 88_000_000, protegido: 'proprio_app' },
  ],
}

export const LISTA_RAM_SO_PROTEGIDOS: ListaRam = { ...LISTA_RAM, elegiveis: 0, grupos: LISTA_RAM.grupos.filter(g => g.protegido !== null) }

export const RESULTADO_FECHAMENTO: ResultadoFechamento = {
  fechamento_id: 5,
  livre_antes: 4_800_000_000,
  livre_depois: 6_100_000_000,
  fechados: 4,
  itens: [
    { item_id: 1, pid: 10, nome: 'chrome.exe', nome_exibicao: 'Google Chrome', exe: null, bytes: 1_000_000_000, resultado: 'fechado', motivo: null, reabrir_id: 1 },
    { item_id: 2, pid: 11, nome: 'chrome.exe', nome_exibicao: 'Google Chrome', exe: null, bytes: 1_140_000_000, resultado: 'fechado', motivo: null, reabrir_id: null },
    { item_id: 3, pid: 20, nome: 'discord.exe', nome_exibicao: 'Discord', exe: null, bytes: 812_000_000, resultado: 'fechado', motivo: null, reabrir_id: 3 },
    { item_id: 4, pid: 30, nome: 'teams.exe', nome_exibicao: 'Microsoft Teams', exe: null, bytes: 740_000_000, resultado: 'acesso_negado', motivo: 'Acesso negado pelo Windows; continua aberto', reabrir_id: null },
  ],
}

export const DIAGNOSTICO: DiagnosticoMemoria = {
  total_bytes: 16_000_000_000,
  em_uso_bytes: 11_200_000_000,
  livre_bytes: 4_800_000_000,
  cache_bytes: 3_100_000_000,
  maiores: [{ nome_exibicao: 'Google Chrome', bytes: 2_140_000_000 }],
}

export const FECHAMENTOS: Fechamento[] = [
  { id: 4, criado_em: 1_765_000_000, livre_antes: 4_000_000_000, livre_depois: 5_000_000_000, itens: [] },
]

type Respostas = Record<string, unknown>

/** Responde como o backend; texto em `erros` vira rejeição (o Rust devolve texto) */
export function responderOtimizacoes(trocas: Respostas = {}, erros: Record<string, string> = {}) {
  const base: Respostas = {
    get_ajustes: AJUSTES,
    get_perfis: PERFIS,
    get_inicializacao: INICIALIZACAO,
    aplicar_ajuste: { ajuste: 'game_dvr', estado: 'aplicado', registro_id: 77 },
    aplicar_perfil: RESULTADO_PERFIL_OK,
    aplicar_inicializacao: RESULTADO_INICIALIZACAO,
    desfazer_otimizacao: RESULTADO_DESFAZER,
    desfazer_lote_otimizacao: RESULTADO_DESFAZER,
    get_historico_otimizacoes: [],
    get_historico_fechamentos: [],
    get_lista_ram: LISTA_RAM,
    fechar_programas: RESULTADO_FECHAMENTO,
    get_fase_ram: { fase: 'ocioso' },
    reabrir_programa: null,
    get_diagnostico_memoria: DIAGNOSTICO,
    get_drivers: { estado: 'lido', drivers: [] },
    get_pagefile: { estado: 'lido', pagefile: { tamanho_mb: 8192, pico_mb: 3482, gerenciado: true, percentual_pico: 42 } },
    get_dns: { disponivel: true, motivo: null, erro: null, servidores: [], adaptadores: [], pendentes: 0, em_andamento: null, segundos_contagem: 60 },
  }
  const respostas = { ...base, ...trocas }
  return async (comando: string): Promise<unknown> => {
    const erro = erros[comando]
    if (erro !== undefined) throw erro
    return respostas[comando]
  }
}
