import type { MetricaRede } from './useMetricaRede'

// Adaptadores que o Windows lista mas que não são a conexão do usuário (filtros de driver,
// máquinas virtuais, VPN, Bluetooth). Nomes reais vistos no Windows, ex.:
// "Ethernet-ExitLag NDIS LightWeight Filter-0000". Espelha `coleta/rede.rs` (`nome_e_virtual`)
const NOMES_VIRTUAIS = [
  'lightweight filter',
  'virtual',
  'vethernet',
  'vpn',
  'vmware',
  'virtualbox',
  'npcap',
  'bluetooth',
  'loopback',
  'teredo',
  'isatap',
  'wan miniport',
]

export function ehVirtual(nome: string): boolean {
  const n = nome.toLowerCase()
  return NOMES_VIRTUAIS.some(termo => n.includes(termo))
}

const trafego = (i: MetricaRede) => i.down_bps + i.up_bps
const acumulado = (i: MetricaRede) => i.down_mb_total + i.up_mb_total

// Só troca de interface quando a outra tem mais que o dobro do tráfego da atual:
// sem isso, duas interfaces com tráfego parecido alternam a cada segundo
const FATOR_TROCA = 2

/**
 * Interface "principal" da rede: a de maior tráfego entre as físicas; empate (rede parada)
 * vai para a de maior total acumulado. Se todas parecem virtuais, não filtra.
 * `anterior` é o nome da principal da leitura passada (histerese).
 */
export function escolherPrincipal(lista: MetricaRede[], anterior?: string | null): MetricaRede | null {
  const fisicas = lista.filter(i => !ehVirtual(i.interface))
  const candidatas = fisicas.length > 0 ? fisicas : lista
  const melhor = candidatas.reduce<MetricaRede | null>((m, i) => {
    if (!m) return i
    const dif = trafego(i) - trafego(m)
    if (dif !== 0) return dif > 0 ? i : m
    return acumulado(i) > acumulado(m) ? i : m
  }, null)
  if (!melhor) return null

  const atual = candidatas.find(i => i.interface === anterior)
  if (atual && trafego(melhor) <= trafego(atual) * FATOR_TROCA) return atual
  return melhor
}
