Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 8
ManifestDPIAware true
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"

Name "VRCQ"
OutFile "${OUTPUT}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "VRCQ"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "VRCQ Setup"
VIAddVersionKey "LegalCopyright" "VRCQ contributors"
Icon "${ICON}"
!ifndef ONLINE
; The signed package keeps the /S and /D=path contract used by older clients.
InstallDir "$LOCALAPPDATA\Programs\VRCQ"
UninstallIcon "${ICON}"

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRCQ"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define LINK "$SMPROGRAMS\VRCQ.lnk"
Var Update
!endif

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "VRCQ requires 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  ${IfNot} ${Silent}
    InitPluginsDir
!ifdef ONLINE
    File "/oname=$PLUGINSDIR\VRCQ-Installer.exe" "${WINDOW}"
    ClearErrors
    ExecWait '"$PLUGINSDIR\VRCQ-Installer.exe"'
!else
    ; Old links open the full package directly. Reuse the window already
    ; packed for removal, in picker mode, without storing it a second time.
    ClearErrors
    WriteUninstaller "$PLUGINSDIR\Picker.exe"
    ${IfNot} ${Errors}
      ; A user closing the picker can return a nonzero status. Only report
      ; a launch error here, as the window handles its own errors.
      ExecWait '"$PLUGINSDIR\Picker.exe" /PICKVERSION _?=$PLUGINSDIR' $0
    ${EndIf}
!endif
    ${If} ${Errors}
      MessageBox MB_OK|MB_ICONSTOP "Could not open VRCQ Setup."
    ${EndIf}
    Quit
  ${EndIf}
!ifdef ONLINE
  ; Only VRCQ-Setup.exe can install silently.
  Abort
FunctionEnd

Section
SectionEnd
!else
  SetShellVarContext current
  SetRegView 64
  ; Update in place. Startup entries and MCP clients refer to this folder.
  ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\VRCQ.exe"
    StrCpy $INSTDIR $0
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

Section "VRCQ"
  SetOutPath "$INSTDIR"
  ; Extract before changing the running version. Other VRCQ processes (MCP
  ; or startup watchers) can keep their old image mapped until they exit.
  File /oname=VRCQ.next "${SOURCE}/VRCQ.exe"
  File "${SOURCE}/LICENSE.txt"
  File "${SOURCE}/ThirdPartyNotices.txt"
  ; Versions up to 0.0.12 installed these pages. The guide replaces them.
  Delete "$INSTDIR\Start.txt"
  Delete "$INSTDIR\docs\MCP.md"
  Delete "$INSTDIR\docs\Studio.md"
  RMDir "$INSTDIR\docs"
  SetOverwrite off
  ; Product manifests go here. VRCQ ships none.
  CreateDirectory "$INSTDIR\Manifests"
  SetOutPath "$INSTDIR\examples\Studio"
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
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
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

Function un.onInit
  ${IfNot} ${Silent}
    ${GetParameters} $0
    StrCpy $1 ""
    ClearErrors
    ${GetOptions} $0 "/PICKVERSION" $2
    ${If} ${Errors}
      StrCpy $1 '"--uninstall=$INSTDIR"'
      ; Settings in VRCQ asks before it starts the uninstaller.
      ClearErrors
      ${GetOptions} $0 "/CONFIRMED" $2
      ${IfNot} ${Errors}
        StrCpy $1 '$1 --confirmed'
      ${EndIf}
    ${EndIf}
    InitPluginsDir
    File "/oname=$PLUGINSDIR\VRCQ-Installer.exe" "${WINDOW}"
    SetOutPath $TEMP
    ClearErrors
    ExecWait '"$PLUGINSDIR\VRCQ-Installer.exe" $1'
    ${If} ${Errors}
      MessageBox MB_OK|MB_ICONSTOP "Could not open VRCQ Setup."
    ${EndIf}
    Quit
  ${EndIf}
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  SetOutPath $TEMP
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
    Abort
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL}"
  Delete "${LINK}"
  Delete "$INSTDIR\Start.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\ThirdPartyNotices.txt"
  Delete "$INSTDIR\Uninstall.exe"
  ; Keep added profiles, examples and per-user settings.
  RMDir "$INSTDIR\Manifests"
  RMDir "$INSTDIR"
SectionEnd
!endif
