# Versão PowerShell de baixar-presentmon.sh (D-050): baixa o PresentMon da página oficial de
# releases da Intel e só guarda se o SHA-256 bater. O binário não vai para o git.
#   Fonte: https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.1
$ErrorActionPreference = 'Stop'
$Versao = '2.6.1'
$Sha256 = '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a'
$Url = "https://github.com/GameTechDev/PresentMon/releases/download/v$Versao/PresentMon-$Versao-x64.exe"
$Destino = Join-Path $PSScriptRoot '..\src-tauri\recursos\presentmon\PresentMon.exe'
$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("presentmon-" + [guid]::NewGuid().ToString('N') + '.exe')
try {
  Write-Host "Baixando PresentMon $Versao..."
  Invoke-WebRequest -Uri $Url -OutFile $Tmp
  $Obtido = (Get-FileHash -Algorithm SHA256 -Path $Tmp).Hash.ToLower()
  if ($Obtido -ne $Sha256) {
    throw "SHA-256 diferente do esperado. Nada foi guardado. esperado=$Sha256 obtido=$Obtido"
  }
  Move-Item -Force -Path $Tmp -Destination $Destino
  Write-Host "OK: PresentMon $Versao conferido e guardado em $Destino"
} finally {
  if (Test-Path $Tmp) { Remove-Item -Force $Tmp }
}
