// Regras puras do Explorar disco (RN23): formatos, caminho e mapa de tamanhos. Sem React nem Tauri.
import type { Entrada } from '../../hooks/explorar'

const UNIDADES = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']

const numero = (valor: number, casas: number) =>
  valor.toLocaleString('pt-BR', { minimumFractionDigits: casas, maximumFractionDigits: casas })

/** 231,4 GB, 512 B (base 1024, como o sistema mostra o espaço do disco) */
export function formatarBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—'
  let valor = bytes
  let i = 0
  while (valor >= 1024 && i < UNIDADES.length - 1) {
    valor /= 1024
    i++
  }
  return i === 0 ? `${Math.round(valor)} B` : `${numero(valor, 1)} ${UNIDADES[i]}`
}

export const formatarInteiro = (n: number) => Math.round(n).toLocaleString('pt-BR')

/** Cronômetro 00:14 */
export function formatarCronometro(segundos: number): string {
  const total = Math.max(0, Math.floor(segundos))
  const dois = (n: number) => String(n).padStart(2, '0')
  return `${dois(Math.floor(total / 60))}:${dois(total % 60)}`
}

/** 38 s, 2 min 05 s (nunca 0 s: varredura instantânea diz 1 s) */
export function formatarDuracao(segundos: number): string {
  const total = Math.max(1, Math.round(segundos))
  if (total < 60) return `${total} s`
  return `${Math.floor(total / 60)} min ${String(total % 60).padStart(2, '0')} s`
}

/** Degraus do caminho, do disco até a pasta ("Disco C:", "Users", "demo"); espelha o Rust */
export function rotulosDoCaminho(caminho: string): string[] {
  const partes = caminho.split(/[\\/]+/).filter((p) => p !== '')
  if (/^[A-Za-z]:$/.test(partes[0] ?? '')) partes[0] = `Disco ${partes[0]}`
  else if (/^[\\/]/.test(caminho)) partes.unshift('Raiz')
  return partes
}

/** "...\demo\Downloads": as duas últimas pastas, com o separador do próprio caminho */
export function encurtarCaminho(caminho: string): string {
  const separador = caminho.includes('\\') ? '\\' : '/'
  const partes = caminho.split(/[\\/]+/).filter((p) => p !== '')
  if (partes.length <= 2) return caminho
  return `...${separador}${partes.slice(-2).join(separador)}`
}

const mesmoDia = (a: Date, b: Date) => a.toDateString() === b.toDateString()
const hora = (d: Date) => d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', hour12: false })

/** "hoje, 09:12", "ontem, 21:40" ou a data */
export function formatarQuando(segundos: number, agora: Date): string {
  const data = new Date(segundos * 1000)
  const ontem = new Date(agora)
  ontem.setDate(agora.getDate() - 1)
  if (mesmoDia(data, agora)) return `hoje, ${hora(data)}`
  if (mesmoDia(data, ontem)) return `ontem, ${hora(data)}`
  return `${data.toLocaleDateString('pt-BR')}, ${hora(data)}`
}

/** "há 2 dias", "há 3 horas" (para o balão do mapa) */
export function haQuantoTempo(segundos: number, agora: Date): string {
  const decorrido = Math.max(0, agora.getTime() / 1000 - segundos)
  const unidades: [number, string, string][] = [
    [86400 * 365, 'ano', 'anos'],
    [86400 * 30, 'mês', 'meses'],
    [86400, 'dia', 'dias'],
    [3600, 'hora', 'horas'],
    [60, 'minuto', 'minutos'],
  ]
  for (const [tamanho, singular, plural] of unidades) {
    const n = Math.floor(decorrido / tamanho)
    if (n >= 1) return `há ${n} ${n === 1 ? singular : plural}`
  }
  return 'agora há pouco'
}

// ---- Mapa de tamanhos (treemap) ----

export interface Peca {
  /** Entrada da pasta; None na peça "Não analisado" (junta as pastas ainda não lidas) */
  entrada: Entrada | null
  tipo: 'lida' | 'sem-acesso' | 'nao-analisada'
  peso: number
  /** Posição e tamanho em % do mapa */
  x: number
  y: number
  w: number
  h: number
  /** 0 = a maior; só serve para escurecer menos a cada posição */
  posicao: number
}

const MAX_PECAS = 40
// PREMISSA: pasta sem acesso ou não analisada não tem tamanho; ganha uma área simbólica (3% e 15% da
// área das lidas) só para aparecer hachurada no mapa. A área não representa bytes. Confirmar com: dono
const AREA_SEM_ACESSO = 0.03
const AREA_NAO_ANALISADA = 0.15

interface Item {
  entrada: Entrada | null
  tipo: Peca['tipo']
  peso: number
}

/** Retângulos "quadrados" (Bruls et al.) para pesos já ordenados do maior para o menor */
function quadrados(pesos: number[], largura: number, altura: number) {
  const total = pesos.reduce((a, b) => a + b, 0)
  const areas = pesos.map((p) => (p / total) * largura * altura)
  const saida: { x: number; y: number; w: number; h: number }[] = []
  let [x, y, w, h] = [0, 0, largura, altura]

  const pior = (linha: number[], lado: number) => {
    const soma = linha.reduce((a, b) => a + b, 0)
    return Math.max((lado * lado * Math.max(...linha)) / (soma * soma), (soma * soma) / (lado * lado * Math.min(...linha)))
  }
  const fechar = (linha: number[]) => {
    const soma = linha.reduce((a, b) => a + b, 0)
    if (w >= h) {
      // Coluna à esquerda, peças empilhadas
      const largColuna = soma / h
      let topo = y
      for (const a of linha) {
        saida.push({ x, y: topo, w: largColuna, h: a / largColuna })
        topo += a / largColuna
      }
      x += largColuna
      w -= largColuna
    } else {
      const altLinha = soma / w
      let esquerda = x
      for (const a of linha) {
        saida.push({ x: esquerda, y, w: a / altLinha, h: altLinha })
        esquerda += a / altLinha
      }
      y += altLinha
      h -= altLinha
    }
  }

  let linha: number[] = []
  for (const area of areas) {
    const lado = Math.min(w, h)
    if (linha.length === 0 || pior([...linha, area], lado) <= pior(linha, lado)) {
      linha.push(area)
    } else {
      fechar(linha)
      linha = [area]
    }
  }
  if (linha.length > 0) fechar(linha)
  return saida
}

/**
 * Peças do mapa para as entradas de uma pasta. `proporcao` = largura / altura do mapa na tela.
 * Nuvem e "Arquivos soltos" não entram (nuvem não é lida; soltos não são pasta para entrar).
 */
export function montarMapa(entradas: Entrada[], proporcao: number): Peca[] {
  const lidas = entradas.filter((e) => e.tipo === 'pasta' && (e.situacao === 'completa' || e.situacao === 'parcial') && e.bytes > 0)
  const semAcesso = entradas.filter((e) => e.situacao === 'sem_acesso')
  const naoAnalisadas = entradas.filter((e) => e.situacao === 'nao_analisada')
  const base = lidas.reduce((soma, e) => soma + e.bytes, 0) || 1

  const itens: Item[] = [
    ...lidas.map((e): Item => ({ entrada: e, tipo: 'lida', peso: e.bytes })),
    ...semAcesso.map((e): Item => ({ entrada: e, tipo: 'sem-acesso', peso: base * AREA_SEM_ACESSO })),
    ...(naoAnalisadas.length > 0
      ? [{ entrada: null, tipo: 'nao-analisada', peso: base * AREA_NAO_ANALISADA } satisfies Item]
      : []),
  ]
    .sort((a, b) => b.peso - a.peso)
    .slice(0, MAX_PECAS)
  if (itens.length === 0) return []

  const largura = 100 * proporcao
  const retangulos = quadrados(itens.map((i) => i.peso), largura, 100)
  return itens.flatMap((item, posicao) => {
    const r = retangulos[posicao]
    if (!r) return []
    return [{ ...item, posicao, x: (r.x / largura) * 100, y: r.y, w: (r.w / largura) * 100, h: r.h }]
  })
}

/** "Disco C:" para C:\ ; nos demais sistemas, o próprio ponto de montagem ("/", "/Volumes/Jogos") */
export function rotuloDisco(pontoMontagem: string): string {
  const unidade = /^([A-Za-z]:)[\\/]?$/.exec(pontoMontagem)
  return unidade ? `Disco ${(unidade[1] ?? '').toUpperCase()}` : pontoMontagem
}
