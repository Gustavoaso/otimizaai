// Textos dos motivos que o Rust devolve quando uma leitura não existe
// (coleta/sensor.rs, coleta/nvml_leitor.rs, coleta/adlx_leitor.rs e coleta/gpu_uso.rs). Motivo desconhecido ou ausente cai no texto genérico.

export function textoSemTemperatura(componente: 'CPU' | 'GPU', motivo?: string | null): string {
  switch (motivo) {
    case 'sem_sensor_no_windows':
      return `Indisponível: o Windows não expõe a temperatura da ${componente} sem um driver de sensor.`
    case 'sem_sensor':
      return `Indisponível: este computador não tem um sensor de temperatura da ${componente} que o app consiga ler.`
    case 'leitura_invalida':
      return `Indisponível: o sensor da ${componente} respondeu sem um valor válido.`
    case 'sem_nvidia':
      return 'Leitura de temperatura só em placas NVIDIA e AMD; esta placa/driver não expõe.'
    case 'aguardando_leitura':
      return `Lendo a temperatura da ${componente}…`
    case 'leitura_velha':
      return `Indisponível: a leitura da temperatura da ${componente} parou de atualizar.`
    default:
      return `Indisponível: o sistema não informa a temperatura da ${componente}.`
  }
}

export function textoSemUsoCpu(motivo?: string | null): string {
  switch (motivo) {
    case 'contador_cpu_indisponivel':
      return 'Indisponível: o Windows não entregou o uso da CPU nem pela leitura alternativa (WMI).'
    case 'aguardando_leitura':
      return 'Lendo o uso da CPU pela leitura alternativa (WMI)…'
    default:
      return 'Indisponível: o app não conseguiu ler o uso da CPU.'
  }
}

export function textoSemUsoGpu(motivo?: string | null): string {
  switch (motivo) {
    case 'contador_indisponivel':
      return 'Indisponível: o Windows não entregou o contador de uso da GPU.'
    case 'aguardando_leitura':
      return 'Lendo o contador de uso da GPU…'
    case 'leitura_velha':
      return 'Indisponível: o Windows parou de atualizar o contador de uso da GPU.'
    case 'sem_dados':
      return 'Indisponível: o contador de uso da GPU veio vazio; o driver pode não expô-lo.'
    case 'sem_leitura_neste_sistema':
      return 'Indisponível: o app lê o uso da GPU só no Windows e no macOS.'
    default:
      return 'Indisponível: o app não conseguiu ler o uso da GPU.'
  }
}
