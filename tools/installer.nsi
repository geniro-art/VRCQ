Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 8
ManifestDPIAware true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"

Name "VRCQ"
OutFile "${OUTPUT}"
; The folder picker keeps the last component. /D=path replaces the default.
InstallDir "$LOCALAPPDATA\Programs\VRCQ"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "VRCQ"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "VRCQ Setup"
VIAddVersionKey "LegalCopyright" "VRCQ contributors"
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\VRCQ.exe"
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_PRE skipDirectory
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!define MUI_PAGE_CUSTOMFUNCTION_PRE un.skipConfirm
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Japanese"

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRCQ"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define LINK "$SMPROGRAMS\VRCQ.lnk"
Var Update
Var Installed

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "VRCQ requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
  SetRegView 64
  ; Update in place. Startup entries and MCP clients refer to this folder.
  StrCpy $Installed 0
  ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\VRCQ.exe"
    StrCpy $INSTDIR $0
    StrCpy $Installed 1
  ${EndIf}
  StrCpy $Update 0
  ${GetParameters} $0
  ${GetOptions} $0 "/UPDATE=" $1
  ${IfNot} ${Errors}
    ; The old app keeps running until we have opened both handles.
    System::Call 'kernel32::OpenProcess(i 0x100000, i 0, i r1) p.r2'
    System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\VRCQ.Update.$1") p.r3'
    ${If} $2 == 0
    ${OrIf} $3 == 0
      Abort
    ${EndIf}
    System::Call 'kernel32::SetEvent(p r3)'
    System::Call 'kernel32::CloseHandle(p r3)'
    System::Call 'kernel32::WaitForSingleObject(p r2, i 30000) i.r4'
    System::Call 'kernel32::CloseHandle(p r2)'
    ${If} $4 != 0
      Abort
    ${EndIf}
    StrCpy $Update 1
  ${EndIf}
FunctionEnd

Function skipDirectory
  ${If} $Installed == 1
    Abort
  ${EndIf}
FunctionEnd

Section "VRCQ"
  SetOutPath "$INSTDIR"
  ; Extract before changing the running version. Other VRCQ processes (MCP
  ; or startup watchers) can keep their old image mapped until they exit.
  File /oname=VRCQ.next "${SOURCE}/VRCQ.exe"
  File "${SOURCE}/Start.txt"
  File "${SOURCE}/LICENSE.txt"
  File "${SOURCE}/ThirdPartyNotices.txt"
  SetOutPath "$INSTDIR\docs"
  File "${SOURCE}/docs/MCP.md"
  File "${SOURCE}/docs/Studio.md"
  SetOverwrite off
  SetOutPath "$INSTDIR\Manifests"
  File "${SOURCE}/Manifests/Bloom.vrcq.json"
  File "${SOURCE}/Manifests/Longrun.vrcq.json"
  SetOutPath "$INSTDIR\examples\Studio"
  File "${SOURCE}/examples/Studio/bow.json"
  File "${SOURCE}/examples/Studio/portrait.json"
  SetOverwrite on
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  StrCpy $0 ""
  IfFileExists "$INSTDIR\VRCQ.exe" 0 replace
  ClearErrors
  GetTempFileName $0 "$INSTDIR"
  IfErrors failed
  Delete "$0"
  ClearErrors
  Rename "$INSTDIR\VRCQ.exe" "$0"
  IfErrors failed
replace:
  ClearErrors
  Rename "$INSTDIR\VRCQ.next" "$INSTDIR\VRCQ.exe"
  IfErrors 0 installed
  StrCmp $0 "" failed
  Rename "$0" "$INSTDIR\VRCQ.exe"
failed:
  Delete "$INSTDIR\VRCQ.next"
  MessageBox MB_OK|MB_ICONSTOP "Could not replace VRCQ.exe. Close VRCQ and try again." /SD IDOK
  Abort
installed:
  StrCmp $0 "" +2
  Delete "$0"
  CreateShortcut "${LINK}" "$INSTDIR\VRCQ.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "VRCQ"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "geniro-art"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\VRCQ.exe"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Function .onInstSuccess
  ${If} $Update == 1
    Exec '"$INSTDIR\VRCQ.exe"'
  ${EndIf}
FunctionEnd
Function .onInstFailed
  ${If} $Update == 1
    Exec '"$INSTDIR\VRCQ.exe"'
  ${EndIf}
FunctionEnd

; Settings in VRCQ asks before it starts the uninstaller.
Function un.skipConfirm
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/CONFIRMED" $1
  ${IfNot} ${Errors}
    Abort
  ${EndIf}
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  ; The startup watcher exits once its entry is gone. Remove that first, then
  ; wait for it and for the app that opened the uninstaller.
  StrCpy $2 0
  ReadRegStr $0 HKCU "${RUN}" "VRCQ"
  ${If} $0 == '"$INSTDIR\VRCQ.exe" --watch'
  ${OrIf} $0 == '"$INSTDIR\VRCQ.exe" --watch-unity'
  ${OrIf} $0 == '"$INSTDIR\VRCQ.exe" --watch-both'
    DeleteRegValue HKCU "${RUN}" "VRCQ"
    StrCpy $2 1
  ${EndIf}
  ${For} $1 1 40
    ClearErrors
    Delete "$INSTDIR\VRCQ.exe"
    ${IfNot} ${Errors}
      ${Break}
    ${EndIf}
    Sleep 250
  ${Next}
  ${If} ${FileExists} "$INSTDIR\VRCQ.exe"
    ${If} $2 == 1
      WriteRegStr HKCU "${RUN}" "VRCQ" $0
    ${EndIf}
    MessageBox MB_OK|MB_ICONSTOP "VRCQ is still in use. Close VRCQ and any MCP client connected to it, then try again." /SD IDOK
    Abort
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL}"
  Delete "${LINK}"
  Delete "$INSTDIR\Start.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\ThirdPartyNotices.txt"
  Delete "$INSTDIR\docs\MCP.md"
  Delete "$INSTDIR\docs\Studio.md"
  RMDir "$INSTDIR\docs"
  Delete "$INSTDIR\Uninstall.exe"
  ; Keep editable profiles, examples and per-user settings.
  RMDir "$INSTDIR"
SectionEnd
