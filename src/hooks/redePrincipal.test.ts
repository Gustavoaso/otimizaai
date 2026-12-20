import { describe, expect, it } from 'vitest'
import { ehVirtual, escolherPrincipal } from './redePrincipal'
import type { MetricaRede } from './useMetricaRede'

const rede = (interfaceNome: string, down_bps = 0, up_bps = 0, totalMb = 0): MetricaRede => ({
  interface: interfaceNome,
  down_bps,
  up_bps,
  down_mb_total: totalMb,
  up_mb_total: 0,
})

// Nomes como o sysinfo os devolve no Windows
const EXITLAG = 'Ethernet-ExitLag NDIS LightWeight Filter-0000'
const WFP = 'Ethernet-WFP Native MAC Layer LightWeight Filter-0000'

describe('ehVirtual', () => {
  it('reconhece adaptadores virtuais e filtros do Windows, sem diferenciar maiúsculas', () => {
    for (const nome of [
      EXITLAG,
      'vEthernet (Default Switch)',
      'VMware Network Adapter VMnet8',
      'VirtualBox Host-Only Network',
      'Ethernet 2-Npcap Packet Driver (NPCAP)-0000',
      'Bluetooth Device (Personal Area Network)',
      'Loopback Pseudo-Interface 1',
      'Teredo Tunneling Pseudo-Interface',
      'isatap.{1A2B}',
      'WAN Miniport (IP)',
      'NordLynx VPN',
    ]) {
      expect(ehVirtual(nome), nome).toBe(true)
    }
  })

  it('não confunde placa real com virtual', () => {
    for (const nome of ['Ethernet', 'Wi-Fi', 'Realtek Gaming 2.5GbE Family Controller', 'en0']) {
      expect(ehVirtual(nome), nome).toBe(false)
    }
  })
})

describe('escolherPrincipal', () => {
  it('lista vazia não tem principal', () => {
    expect(escolherPrincipal([])).toBeNull()
  })

  it('rede parada: ignora o filtro do ExitLag, mesmo vindo primeiro', () => {
    const lista = [rede(EXITLAG), rede(WFP), rede('Ethernet', 0, 0, 500)]
    expect(escolherPrincipal(lista)?.interface).toBe('Ethernet')
  })

  it('o virtual com mais tráfego não vence a física', () => {
    const lista = [rede('vEthernet (WSL)', 9_000_000, 0), rede('Wi-Fi', 1_000, 0)]
    expect(escolherPrincipal(lista)?.interface).toBe('Wi-Fi')
  })

  it('empate de tráfego vai para o maior total acumulado', () => {
    const lista = [rede('Wi-Fi', 0, 0, 100), rede('Ethernet', 0, 0, 900)]
    expect(escolherPrincipal(lista)?.interface).toBe('Ethernet')
  })

  it('se todas parecem virtuais, não filtra', () => {
    const lista = [rede(EXITLAG, 10, 0), rede(WFP, 500, 0)]
    expect(escolherPrincipal(lista)?.interface).toBe(WFP)
  })

  it('histerese: mantém a atual se a outra não tem mais que o dobro do tráfego', () => {
    const lista = [rede('Wi-Fi', 1_000, 0), rede('Ethernet', 1_800, 0)]
    expect(escolherPrincipal(lista, 'Wi-Fi')?.interface).toBe('Wi-Fi')
    expect(escolherPrincipal(lista, null)?.interface).toBe('Ethernet')
  })

  it('histerese: troca quando a outra passa muito a atual, e quando a atual sumiu', () => {
    const lista = [rede('Wi-Fi', 1_000, 0), rede('Ethernet', 5_000, 0)]
    expect(escolherPrincipal(lista, 'Wi-Fi')?.interface).toBe('Ethernet')
    expect(escolherPrincipal([rede('Ethernet', 10, 0)], 'Wi-Fi')?.interface).toBe('Ethernet')
  })

  it('histerese: tudo parado mantém a atual, não volta à de maior total', () => {
    const lista = [rede('Wi-Fi', 0, 0, 10), rede('Ethernet', 0, 0, 900)]
    expect(escolherPrincipal(lista, 'Wi-Fi')?.interface).toBe('Wi-Fi')
  })

  it('a anterior virtual (filtrada) não é mantida', () => {
    const lista = [rede(EXITLAG, 100, 0), rede('Ethernet', 50, 0)]
    expect(escolherPrincipal(lista, EXITLAG)?.interface).toBe('Ethernet')
  })
})
