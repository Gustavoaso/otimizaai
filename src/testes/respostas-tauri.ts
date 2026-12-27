// Respostas fictícias dos commands do Rust, para os testes de tela

export const RESPOSTAS: Record<string, unknown> = {
  get_metricas_cpu: {
    uso_total: 55,
    uso_por_nucleo: [40, 92],
    frequencia_mhz: 3200,
    temperatura_c: 62,
    num_nucleos_fisicos: 1,
    num_nucleos_logicos: 2,
  },
  get_metricas_gpu: {
    uso_pct: null,
    temperatura_c: null,
    vram_usada_mb: null,
    vram_total_mb: null,
    nome: null,
  },
  get_metricas_ram: {
    usada_mb: 12288,
    total_mb: 16384,
    uso_pct: 75,
    swap_usada_mb: 512,
    swap_total_mb: 2048,
    swap_uso_pct: 25,
  },
  get_metricas_disco: [
    { nome: 'disco-exemplo', ponto_montagem: '/', usado_gb: 480, total_gb: 500, uso_pct: 96, tipo: 'SSD', saude: 'Crit', leitura_mb_s: null, escrita_mb_s: null },
  ],
  get_metricas_rede: [
    { interface: 'en0', down_bps: 5_000_000, up_bps: 250_000, down_mb_total: 2048, up_mb_total: 256 },
  ],
  calcular_health_score: {
    score: 80, status: 'Ok', cpu_score: 80, gpu_score: 100, ram_score: 75, disco_score: 40,
  },
  get_historico: [],
  // Os dois históricos do backend sempre devolvem lista; as abas leem o tamanho para o contador
  get_historico_otimizacoes: [],
  get_historico_limpeza: [],
  get_aviso_historico: null,
  get_atalhos_explorar: [],
  get_recentes_explorar: [],
  get_tema: 'escuro',
  get_limiares: { cpuUso: 90, cpuTemperatura: 85, gpuTemperatura: 85, ramUso: 90, discoUso: 95 },
}

export function responderComando(trocas: Record<string, unknown> = {}) {
  const respostas = { ...RESPOSTAS, ...trocas }
  return async (comando: string): Promise<unknown> => {
    const resposta = respostas[comando]
    if (resposta instanceof Error) throw resposta
    return resposta
  }
}
