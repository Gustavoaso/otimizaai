// Limiares do diagnóstico inteligente (RN28). Todos são premissas revisáveis: ficam neste
// arquivo para ajustar num lugar só. Temperatura e limites Críticos NÃO estão aqui de propósito:
// vêm dos limiares da RN18 (Configurações), para o diagnóstico não discordar das telas.

// PREMISSA: a janela de análise padrão é de 5 min (as de 60 min e 24 h chegam por escolha do usuário)
export const JANELA_PADRAO_SEGUNDOS = 300

// PREMISSA: CPU média acima de 75% na janela já é carga sustentada (igual ao limite de Atenção da RN18)
export const CPU_ALTA_PCT = 75

// PREMISSA: RAM média acima de 85% na janela indica pressão de memória (abaixo do Crítico de 90%)
export const RAM_ALTA_PCT = 85

// PREMISSA: swap acima de 25% em uso agora (a swap não é gravada no histórico, só a leitura atual)
export const SWAP_ALTA_PCT = 25

// PREMISSA: disco "quase cheio" acima de 90% de uso no maior volume (RN18 usa o maior volume)
export const DISCO_CHEIO_PCT = 90

// PREMISSA: a análise de uma janela só vale com 90% dela coberta por amostras, para não concluir
// sobre meia dúzia de pontos
export const COBERTURA_MINIMA = 0.9

// PREMISSA: refazer a análise a cada 60 s basta para um diagnóstico (poupa CPU, RN11)
export const REANALISE_MS = 60_000

// PREMISSA: mostrar até 3 maiores consumidores de memória no achado de RAM
export const MAX_CONSUMIDORES = 3
