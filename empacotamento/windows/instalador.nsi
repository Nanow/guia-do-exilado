; O instalador do Guia do Exilado no Windows. Quem o gera é o `cargo xtask pacotes --sistema windows`, pelo makensis
; (NSIS 3), que passa VERSAO, EXE (o guia-do-exilado.exe de release), RAIZ (a raiz do repositório) e SAIDA.
;
; Os caminhos depois da RAIZ vão com "\": no Windows, o `File` só separa as pastas por ela (com "/", o NSIS não achou o
; LICENSE, 06/12/2026), e o makensis do Linux troca "\" por "/" sozinho.
;
; Instala por usuário, sem pedir administrador, em %LOCALAPPDATA%\Programs\Guia do Exilado (a pasta pode ser trocada),
; com atalhos no menu Iniciar e na área de trabalho. O desinstalar.exe fica ao lado do .exe: é por ele que o app sabe
; que foi instalado (WINDOWS_UNINSTALLER, em gde-net/src/updater.rs), e o atualizador troca o .exe ali mesmo. Os dados
; do jogador (%APPDATA%\guia-do-exilado) não são apagados ao desinstalar: são os mesmos da 0.6.0.

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true

!include "MUI2.nsh"

!define NOME "Guia do Exilado"
!define EXECUTAVEL "guia-do-exilado.exe"
!define DESINSTALADOR "desinstalar.exe"
!define CHAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\guia-do-exilado"

Name "${NOME}"
OutFile "${SAIDA}"
InstallDir "$LOCALAPPDATA\Programs\${NOME}"
InstallDirRegKey HKCU "${CHAVE}" "InstallLocation"
BrandingText "${NOME} ${VERSAO}"

VIProductVersion "${VERSAO}.0"
VIAddVersionKey /LANG=0 "ProductName" "${NOME}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSAO}"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=0 "FileDescription" "${NOME} ${VERSAO}"
VIAddVersionKey /LANG=0 "LegalCopyright" "MIT"

!define MUI_ICON "${RAIZ}\assets\icones\app\app.ico"
!define MUI_UNICON "${RAIZ}\assets\icones\app\app.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_LICENSE "${RAIZ}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXECUTAVEL}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; O primeiro é o padrão; o NSIS escolhe pelo idioma do Windows.
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "English"

Section
  SetOutPath "$INSTDIR"
  File "/oname=${EXECUTAVEL}" "${EXE}"
  File "/oname=LICENSE.txt" "${RAIZ}\LICENSE"
  File "/oname=NOTICE.md" "${RAIZ}\NOTICE.md"
  WriteUninstaller "$INSTDIR\${DESINSTALADOR}"

  CreateShortcut "$SMPROGRAMS\${NOME}.lnk" "$INSTDIR\${EXECUTAVEL}"
  CreateShortcut "$DESKTOP\${NOME}.lnk" "$INSTDIR\${EXECUTAVEL}"

  ; "Aplicativos instalados" do Windows. A versão daqui fica a da instalação: a atualização troca só o .exe.
  WriteRegStr HKCU "${CHAVE}" "DisplayName" "${NOME}"
  WriteRegStr HKCU "${CHAVE}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${CHAVE}" "Publisher" "${NOME}"
  WriteRegStr HKCU "${CHAVE}" "DisplayIcon" "$INSTDIR\${EXECUTAVEL}"
  WriteRegStr HKCU "${CHAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CHAVE}" "UninstallString" '"$INSTDIR\${DESINSTALADOR}"'
  WriteRegDWORD HKCU "${CHAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CHAVE}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ; Também as sobras do atualizador (o .exe antigo e o download pela metade).
  Delete "$INSTDIR\${EXECUTAVEL}"
  Delete "$INSTDIR\${EXECUTAVEL}.old"
  Delete "$INSTDIR\${EXECUTAVEL}.part"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\NOTICE.md"
  Delete "$INSTDIR\${DESINSTALADOR}"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${NOME}.lnk"
  Delete "$DESKTOP\${NOME}.lnk"
  DeleteRegKey HKCU "${CHAVE}"
SectionEnd
