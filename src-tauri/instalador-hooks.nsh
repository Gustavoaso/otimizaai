; Ganchos do instalador NSIS (Tauri `bundle.windows.nsis.installerHooks`). D-092, RN30.
; O UAC do instalador (perMachine) é o consentimento: aqui se registra a tarefa agendada que liga o
; `sensores-helper` com privilégio alto, sem UAC a cada abertura do app. A desinstalação a remove.
; Atualizações reinstalam, então o POSTINSTALL recria a tarefa (`/f`). O nome da tarefa e o caminho do
; auxiliar precisam ser iguais aos de `src-tauri/src/coleta/sensores_helper.rs` (um teste confere).
; PREMISSA: este arquivo não compila no Linux; conferir numa VM Windows (instalar, `schtasks /query /tn OtimizaAi-Sensores /xml`,
; desinstalar). $SYSDIR no instalador de 32 bits aponta para SysWOW64, onde o schtasks.exe também existe e fala com o
; mesmo Agendador.

!macro NSIS_HOOK_PREINSTALL
  ; Atualização: o auxiliar em uso trava a troca do arquivo. Ele já encerra sozinho sem o app; isto cobre o resto
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM sensores-helper.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Push $R0
  Push $R1
  Push $R2
  Push $R3
  Push $R4
  Push $R5
  Push $R6
  Push $R7
  ReadEnvStr $R1 USERDOMAIN
  ReadEnvStr $R2 USERNAME
  ; Guarda 1 (D-035): tarefa elevada só se a instalação estiver em Program Files (gravável só por administrador).
  ; Em pasta gravável por usuário comum seria código elevado sem UAC. $R4 = 1 quando pode registrar.
  StrCpy $R4 "0"
  StrCpy $R5 "$INSTDIR\"
  StrCpy $R0 "$PROGRAMFILES64\"
  StrLen $R6 "$R0"
  StrCpy $R7 "$R5" $R6
  ${If} $R7 == "$R0"
    StrCpy $R4 "1"
  ${EndIf}
  StrCpy $R0 "$PROGRAMFILES\"
  StrLen $R6 "$R0"
  StrCpy $R7 "$R5" $R6
  ${If} $R7 == "$R0"
    StrCpy $R4 "1"
  ${EndIf}
  ; Guarda 1b: caminho com ".." passaria no prefixo e sairia de Program Files. $R5 termina em "\", então
  ; "\.." no fim também vira "\..\" e é pego aqui. Recusa se houver "\..\" em qualquer posição.
  StrCpy $R6 "0"
  ${While} $R4 == "1"
    StrCpy $R7 "$R5" 4 $R6
    ${If} $R7 == ""
      ${Break}
    ${EndIf}
    ${If} $R7 == "\..\"
      StrCpy $R4 "0"
    ${EndIf}
    IntOp $R6 $R6 + 1
  ${EndWhile}
  ; Guarda 2: o XML leva domínio e usuário sem escape; com < > & " ' não registra
  StrCpy $R5 "$R1$R2"
  StrCpy $R6 "0"
  ${While} $R4 == "1"
    StrCpy $R7 "$R5" 1 $R6
    ${If} $R7 == ""
      ${Break}
    ${EndIf}
    ${If} $R7 == "<"
    ${OrIf} $R7 == ">"
    ${OrIf} $R7 == "&"
    ${OrIf} $R7 == '"'
    ${OrIf} $R7 == "'"
      StrCpy $R4 "0"
    ${EndIf}
    IntOp $R6 $R6 + 1
  ${EndWhile}
  ${If} $R4 != "1"
    ; Fora da regra: apaga tarefa antiga, não registra e segue instalando sem sensores
    nsExec::Exec '"$SYSDIR\schtasks.exe" /delete /f /tn "OtimizaAi-Sensores"'
    Pop $0
  ${Else}
    ; XML na pasta de instalação (só administrador grava ali): um processo comum não troca o arquivo entre escrever e registrar
    StrCpy $R0 "$INSTDIR\sensores-helper\tarefa-sensores.xml"
    FileOpen $R3 "$R0" w
    ${If} $R3 != ""
      FileWriteWord $R3 "65279"
      FileWriteUTF16LE $R3 '<?xml version="1.0" encoding="UTF-16"?>$\r$\n'
      FileWriteUTF16LE $R3 '<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">$\r$\n'
      FileWriteUTF16LE $R3 '<RegistrationInfo><Description>OtimizaAi: leitura de sensores (somente leitura). Criada pelo instalador e removida na desinstalacao.</Description></RegistrationInfo>$\r$\n'
      FileWriteUTF16LE $R3 '<Triggers />$\r$\n'
      FileWriteUTF16LE $R3 '<Principals><Principal id="Author"><UserId>$R1\$R2</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>$\r$\n'
      FileWriteUTF16LE $R3 '<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><AllowHardTerminate>true</AllowHardTerminate><StartWhenAvailable>false</StartWhenAvailable><AllowStartOnDemand>true</AllowStartOnDemand><Enabled>true</Enabled><Hidden>false</Hidden><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority></Settings>$\r$\n'
      FileWriteUTF16LE $R3 '<Actions Context="Author"><Exec><Command>$INSTDIR\sensores-helper\sensores-helper.exe</Command></Exec></Actions>$\r$\n'
      FileWriteUTF16LE $R3 '</Task>$\r$\n'
      FileClose $R3
      nsExec::Exec '"$SYSDIR\schtasks.exe" /create /f /tn "OtimizaAi-Sensores" /xml "$R0"'
      Pop $0
      Delete "$R0"
    ${EndIf}
  ${EndIf}
  Pop $R7
  Pop $R6
  Pop $R5
  Pop $R4
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$SYSDIR\schtasks.exe" /delete /f /tn "OtimizaAi-Sensores"'
  Pop $0
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM sensores-helper.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Só a pasta do app em %ProgramData% (saída dos sensores); nada fora dela
  ; (a constante de ProgramData não existe no NSIS: lê a variável de ambiente; vazia, não apaga nada)
  Push $R0
  ReadEnvStr $R0 ProgramData
  ${If} $R0 != ""
    RMDir /r "$R0\OtimizaAi"
  ${EndIf}
  Pop $R0
!macroend
