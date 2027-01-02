; Instalador do SolarMusic em Rust (NSIS). Fica separado do SolarMusic antigo: os dois podem estar instalados. Instala só para este usuário, sem pedir senha de administrador.
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!define CHAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\SolarMusicRust"

Name "SolarMusic Rust"
OutFile "${SAIDA}"
InstallDir "$LOCALAPPDATA\Programs\SolarMusicRust"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "SolarMusic ${VERSAO}"
VIProductVersion "${VERSAO}.0"
VIAddVersionKey /LANG=1046 "ProductName" "SolarMusic Rust"
VIAddVersionKey /LANG=1046 "FileDescription" "Instalador do SolarMusic"
VIAddVersionKey /LANG=1046 "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=1046 "LegalCopyright" "Projetinhos"

!define MUI_ICON "..\icone.ico"
!define MUI_UNICON "..\icone.ico"
!define MUI_WELCOMEPAGE_TITLE "Bem-vindo ao SolarMusic"
!define MUI_WELCOMEPAGE_TEXT "O seu YouTube Music em telas feitas em Rust, com a letra acompanhando a música e controle pelo celular e pelo Nintendo Switch.$\r$\n$\r$\nEste é um projeto independente, sem ligação com o YouTube ou o Google.$\r$\n$\r$\nClique em Instalar para continuar."
!define MUI_FINISHPAGE_RUN "$INSTDIR\SolarMusicRust.exe"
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
  IfFileExists "$INSTDIR\SolarMusicRust.exe" 0 livre
  ExecWait '"$INSTDIR\SolarMusicRust.exe" --sair'
  StrCpy $1 0
  tenta:
    ClearErrors
    FileOpen $0 "$INSTDIR\SolarMusicRust.exe" a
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
  SetOutPath "$INSTDIR"
  File /r "${PASTA}\*.*"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\SolarMusic Rust.lnk" "$INSTDIR\SolarMusicRust.exe"
  CreateShortcut "$DESKTOP\SolarMusic Rust.lnk" "$INSTDIR\SolarMusicRust.exe"
  WriteRegStr HKCU "${CHAVE}" "DisplayName" "SolarMusic Rust"
  WriteRegStr HKCU "${CHAVE}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${CHAVE}" "Publisher" "Projetinhos"
  WriteRegStr HKCU "${CHAVE}" "DisplayIcon" "$INSTDIR\SolarMusicRust.exe"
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
  Delete "$SMPROGRAMS\SolarMusic Rust.lnk"
  Delete "$DESKTOP\SolarMusic Rust.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SolarMusicRust"
  DeleteRegKey HKCU "${CHAVE}"
  ; apaga só o que o instalador colocou, nada além disso
  Delete "$INSTDIR\SolarMusicRust.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENCAS.txt"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Apagar também o seu login, os ajustes e as letras que você salvou?" /SD IDNO IDNO fica
  RMDir /r "$LOCALAPPDATA\SolarMusicRust"
  fica:
SectionEnd
