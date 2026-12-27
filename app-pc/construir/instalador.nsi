; Instalador do SolarMusic (NSIS). Instala só para este usuário, sem pedir senha de administrador.
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!define CHAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\SolarMusic"

Name "SolarMusic"
OutFile "${SAIDA}"
InstallDir "$LOCALAPPDATA\Programs\SolarMusic"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "SolarMusic ${VERSAO}"
VIProductVersion "${VERSAO}.0"
VIAddVersionKey /LANG=1046 "ProductName" "SolarMusic"
VIAddVersionKey /LANG=1046 "FileDescription" "Instalador do SolarMusic"
VIAddVersionKey /LANG=1046 "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=1046 "LegalCopyright" "Projetinhos"

!define MUI_ICON "..\icone.ico"
!define MUI_UNICON "..\icone.ico"
!define MUI_WELCOMEPAGE_TITLE "Bem-vindo ao SolarMusic"
!define MUI_WELCOMEPAGE_TEXT "O YouTube Music numa janela própria, com a letra acompanhando a música e controle pelo celular e pelo Nintendo Switch.$\r$\n$\r$\nEste é um projeto independente, sem ligação com o YouTube ou o Google.$\r$\n$\r$\nClique em Instalar para continuar."
!define MUI_FINISHPAGE_RUN "$INSTDIR\SolarMusic.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o SolarMusic"
!define MUI_FINISHPAGE_TEXT "Se o Windows perguntar do Firewall, clique em Permitir. Sem isso, o celular e o Switch não conseguem controlar a música."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

; Fecha o app se estiver aberto e espera o arquivo ficar livre
!macro FECHAR
  IfFileExists "$INSTDIR\SolarMusic.exe" 0 livre
  ExecWait '"$INSTDIR\SolarMusic.exe" --sair'
  StrCpy $1 0
  tenta:
    ClearErrors
    FileOpen $0 "$INSTDIR\SolarMusic.exe" a
    IfErrors 0 abriu
    IntOp $1 $1 + 1
    Sleep 500
    IntCmp $1 20 0 tenta 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "O SolarMusic ainda está aberto. Clique com o botão direito no ícone dele perto do relógio, escolha Sair e tente de novo." /SD IDCANCEL IDRETRY repete
    Abort
  repete:
    StrCpy $1 0
    Goto tenta
  abriu:
    FileClose $0
  livre:
!macroend

Section "Instalar"
  !insertmacro FECHAR
  ; tira os arquivos da versão anterior (o login e as letras ficam em outra pasta)
  RMDir /r "$INSTDIR\resources"
  RMDir /r "$INSTDIR\locales"
  SetOutPath "$INSTDIR"
  File /r "${PASTA}\*.*"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\SolarMusic.lnk" "$INSTDIR\SolarMusic.exe"
  ; dono das notificações do Windows (o mesmo nome está no main.js)
  WinShell::SetLnkAUMI "$SMPROGRAMS\SolarMusic.lnk" "projetinhos.solarmusic"
  CreateShortcut "$DESKTOP\SolarMusic.lnk" "$INSTDIR\SolarMusic.exe"
  WriteRegStr HKCU "${CHAVE}" "DisplayName" "SolarMusic"
  WriteRegStr HKCU "${CHAVE}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${CHAVE}" "Publisher" "Projetinhos"
  WriteRegStr HKCU "${CHAVE}" "DisplayIcon" "$INSTDIR\SolarMusic.exe"
  WriteRegStr HKCU "${CHAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CHAVE}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "${CHAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CHAVE}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${CHAVE}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  !insertmacro FECHAR
  WinShell::UninstAppUserModelId "projetinhos.solarmusic"
  Delete "$SMPROGRAMS\SolarMusic.lnk"
  Delete "$DESKTOP\SolarMusic.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SolarMusic"
  DeleteRegKey HKCU "${CHAVE}"
  ; apaga só o que o instalador colocou, nada além disso
  RMDir /r "$INSTDIR\resources"
  RMDir /r "$INSTDIR\locales"
!include "${LISTA}"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Apagar também o seu login, os ajustes e as letras que você salvou?" /SD IDNO IDNO fica
  RMDir /r "$APPDATA\SolarMusic"
  fica:
SectionEnd
