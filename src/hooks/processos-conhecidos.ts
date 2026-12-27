// Catálogo fixo de processos comuns (Windows e macOS) para a lista do Liberar RAM (RN24a.5a).
// Só nomes públicos; nenhum dado pessoal. A descrição informa, não decide: nada é encerrado por ela.

export type Selo = 'seguro' | 'cuidado' | 'desconhecido'

export interface DescricaoProcesso {
  descricao: string
  selo: Selo
}

export const TEXTO_SELO: Record<Selo, string> = {
  seguro: 'Seguro encerrar',
  cuidado: 'Cuidado',
  desconhecido: 'Não sei, não apague',
}

export const DESCRICAO_DESCONHECIDO: DescricaoProcesso = {
  descricao: 'Não sei o que é: não encerre se não souber.',
  selo: 'desconhecido',
}

const navegador = (nome: string): DescricaoProcesso => ({
  descricao: `${nome}, navegador. Encerrar fecha todas as abas e janelas; abas com formulário não enviado perdem o que foi digitado.`,
  selo: 'seguro',
})

const CATALOGO: Record<string, DescricaoProcesso> = {
  chrome: navegador('Google Chrome'),
  'google chrome': navegador('Google Chrome'),
  msedge: navegador('Microsoft Edge'),
  'microsoft edge': navegador('Microsoft Edge'),
  firefox: navegador('Firefox'),
  brave: navegador('Brave'),
  opera: navegador('Opera'),
  safari: navegador('Safari'),
  discord: { descricao: 'Chat de voz e texto. Encerrar desconecta você das conversas e chamadas.', selo: 'seguro' },
  spotify: { descricao: 'Player de música. Encerrar para a música que estiver tocando.', selo: 'seguro' },
  steam: { descricao: 'Loja e biblioteca de jogos. Encerrar fecha o Steam; jogos abertos por ele podem fechar junto.', selo: 'cuidado' },
  steamwebhelper: { descricao: 'Parte do Steam que mostra as telas da loja. Encerrar deixa o Steam sem tela até reabrir.', selo: 'seguro' },
  epicgameslauncher: { descricao: 'Loja e biblioteca de jogos da Epic. Encerrar fecha o launcher.', selo: 'seguro' },
  teams: { descricao: 'Microsoft Teams, reuniões e chat. Encerrar tira você de chamadas em andamento.', selo: 'seguro' },
  'ms-teams': { descricao: 'Microsoft Teams, reuniões e chat. Encerrar tira você de chamadas em andamento.', selo: 'seguro' },
  slack: { descricao: 'Chat de trabalho. Encerrar para de receber mensagens até reabrir.', selo: 'seguro' },
  zoom: { descricao: 'Videochamadas. Encerrar sai da reunião em andamento.', selo: 'seguro' },
  skype: { descricao: 'Chamadas e mensagens. Encerrar tira você de chamadas em andamento.', selo: 'seguro' },
  telegram: { descricao: 'Mensagens. Encerrar para de receber avisos até reabrir.', selo: 'seguro' },
  whatsapp: { descricao: 'Mensagens. Encerrar para de receber avisos até reabrir.', selo: 'seguro' },
  dropbox: { descricao: 'Sincroniza arquivos com a nuvem. Encerrar pausa a sincronização até reabrir.', selo: 'cuidado' },
  onedrive: { descricao: 'Sincroniza arquivos com a nuvem da Microsoft. Encerrar pausa a sincronização até reabrir.', selo: 'cuidado' },
  code: { descricao: 'Visual Studio Code, editor de código. Encerrar fecha o editor; arquivo não salvo se perde.', selo: 'cuidado' },
  node: { descricao: 'Node.js, executa programas e servidores de desenvolvimento. Encerrar derruba o que estiver rodando com ele.', selo: 'cuidado' },
  outlook: { descricao: 'Email e agenda da Microsoft. Encerrar pode perder rascunho não salvo.', selo: 'cuidado' },
  winword: { descricao: 'Microsoft Word. Encerrar à força perde o que não foi salvo.', selo: 'cuidado' },
  excel: { descricao: 'Microsoft Excel. Encerrar à força perde o que não foi salvo.', selo: 'cuidado' },
  powerpnt: { descricao: 'Microsoft PowerPoint. Encerrar à força perde o que não foi salvo.', selo: 'cuidado' },
  explorer: { descricao: 'Explorador de Arquivos, barra de tarefas e área de trabalho do Windows. Encerrar some com a barra e as janelas de pastas até reiniciar o Explorer.', selo: 'cuidado' },
  finder: { descricao: 'Finder, o gerenciador de arquivos e a área de trabalho do Mac. Encerrar fecha as janelas de pastas.', selo: 'cuidado' },
  dock: { descricao: 'Dock do Mac. Encerrar faz a barra sumir por instantes até o sistema abri-la de novo.', selo: 'cuidado' },
  svchost: { descricao: 'Hospedeiro de serviços do Windows. Cada um roda serviços diferentes; encerrar pode derrubar rede, som ou o próprio sistema.', selo: 'cuidado' },
  searchindexer: { descricao: 'Indexador de busca do Windows. Encerrar deixa a busca de arquivos mais lenta até reabrir.', selo: 'cuidado' },
  searchhost: { descricao: 'Busca do menu Iniciar do Windows. Encerrar fecha a busca; ela reabre ao ser usada.', selo: 'seguro' },
  widgets: { descricao: 'Painel de widgets do Windows 11. Encerrar fecha o painel.', selo: 'seguro' },
  msmpeng: { descricao: 'Antivírus Microsoft Defender. Encerrar deixa o computador sem proteção.', selo: 'cuidado' },
  dwm: { descricao: 'Gerenciador de janelas do Windows. Encerrar pode travar a tela.', selo: 'cuidado' },
  winlogon: { descricao: 'Entrada e saída da conta do Windows. Encerrar derruba a sessão.', selo: 'cuidado' },
  csrss: { descricao: 'Parte central do Windows. Encerrar derruba o sistema.', selo: 'cuidado' },
  system: { descricao: 'Núcleo do Windows. Não se encerra.', selo: 'cuidado' },
  windowserver: { descricao: 'Desenha as janelas do Mac. Encerrar derruba a sessão.', selo: 'cuidado' },
  kernel_task: { descricao: 'Núcleo do macOS, também controla o calor. Não se encerra.', selo: 'cuidado' },
  launchd: { descricao: 'Inicia e supervisiona os programas do macOS. Não se encerra.', selo: 'cuidado' },
}

// Map: nomes como 'constructor' não casam com o protótipo do objeto
const POR_CHAVE = new Map(Object.entries(CATALOGO))

/** Nome do processo → chave do catálogo: sem `.exe`, minúsculo, sem sufixo " helper…" dos apps de Mac */
function chaveDe(nome: string): string {
  return nome
    .trim()
    .toLowerCase()
    .replace(/\.exe$/, '')
    .replace(/ helper( \(.*\))?$/, '')
}

export function descreverProcesso(nome: string | null | undefined): DescricaoProcesso {
  if (typeof nome !== 'string') return DESCRICAO_DESCONHECIDO
  return POR_CHAVE.get(chaveDe(nome)) ?? DESCRICAO_DESCONHECIDO
}
