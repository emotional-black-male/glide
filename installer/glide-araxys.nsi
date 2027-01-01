; Per-user offline installer for the reviewed Glide ARAXYS fork.
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!define APP_NAME "Glide ARAXYS"
!define VERSION "1.2.3"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\GlideARAXYS"
!define PAYLOAD "..\release\Glide-Portable"

Name "${APP_NAME}"
OutFile "..\release\Glide-Installer\Glide-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Glide-ARAXYS"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "Glide ARAXYS - offline"
VIProductVersion "1.2.3.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "FileDescription" "Glide ARAXYS offline per-user installer"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT license"

!define MUI_ICON "..\assets\glide.ico"
!define MUI_UNICON "..\assets\glide.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install Glide ARAXYS"
!define MUI_WELCOMEPAGE_TEXT "Install the reviewed offline glass cursor for your Windows account. No administrator access, drivers or automatic downloads are needed.$\r$\n$\r$\nGlide can start automatically when you sign in. Ctrl+Alt+G toggles the effect, and Windows retains its native cursor as a fallback."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Glide.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--quiet"
!define MUI_FINISHPAGE_RUN_TEXT "Start Glide now"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Do not close unrelated installed or portable copies, or overwrite an existing
; registration. Ask the person to quit the running copy first.
Function .onInit
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Glide-ARAXYS"
  ${IfNot} ${RunningX64}
    Goto blocked
  ${EndIf}
  System::Call 'kernel32::OpenMutexW(i 0x00100000, i 0, w "Local\GlideCursor") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    Goto blocked
  ${EndIf}
  System::Call 'kernel32::OpenMutexW(i 0x00100000, i 0, w "Local\GlidePanel") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    Goto blocked
  ${EndIf}
  ReadRegStr $0 HKCU "${RUN}" "Glide"
  ${If} $0 != ""
  ${AndIf} $0 != '"$INSTDIR\Glide.exe" --quiet'
    Goto blocked
  ${EndIf}
  ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} $0 != "$INSTDIR"
    Goto blocked
  ${EndIf}
  IfFileExists "$INSTDIR\*.*" 0 proceed
  IfFileExists "$INSTDIR\manifest.json" proceed blocked
  proceed:
    Return
  blocked:
    SetErrorLevel 1
    IfSilent +2
    MessageBox MB_ICONEXCLAMATION "Glide needs 64-bit Windows, an unused install folder, and no other running or registered Glide copy. Quit the other Glide from its tray menu first."
    Abort
FunctionEnd

Section "Glide (required)" Main
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}\Glide.exe"
  File "${PAYLOAD}\GlidePanel.exe"
  File "${PAYLOAD}\WebView2Loader.dll"
  File "${PAYLOAD}\NativeCursor.cs"
  File "${PAYLOAD}\Stop-Glide.cmd"
  File "${PAYLOAD}\manifest.json"
  File "${PAYLOAD}\LICENSE.txt"
  File "${PAYLOAD}\Font-LICENSE.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Glide ARAXYS"
  CreateShortcut "$SMPROGRAMS\Glide ARAXYS\Glide.lnk" "$INSTDIR\Glide.exe" "" "$INSTDIR\Glide.exe" 0
  CreateShortcut "$SMPROGRAMS\Glide ARAXYS\Uninstall Glide.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION} offline"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Glide.exe"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "Glide ARAXYS fork"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

; Selected by default; the same HKCU value the existing settings panel toggles.
Section "Start automatically when I sign in" Startup
  WriteRegStr HKCU "${RUN}" "Glide" '"$INSTDIR\Glide.exe" --quiet'
SectionEnd

LangString MainText ${LANG_ENGLISH} "Offline cursor, safe fallback watchdog and local settings panel."
LangString StartupText ${LANG_ENGLISH} "Start Glide at each Windows sign-in. You can turn this off in the Glide panel or Windows Startup Apps."
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Main} $(MainText)
  !insertmacro MUI_DESCRIPTION_TEXT ${Startup} $(StartupText)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  ${If} $INSTDIR != "$LOCALAPPDATA\Programs\Glide-ARAXYS"
    SetErrorLevel 1
    Abort
  ${EndIf}
FunctionEnd

Section "Uninstall"
  ; The package's already-tested stop helper verifies process paths before
  ; requesting close/termination, then calls Windows' native cursor restore.
  ; Disable redirection just for the native 64-bit system command interpreter.
  ${DisableX64FSRedirection}
  ExecWait '"$SYSDIR\cmd.exe" /d /c ""$INSTDIR\Stop-Glide.cmd" <NUL"' $0
  ${EnableX64FSRedirection}
  ${If} $0 != 0
    SetErrorLevel 1
    IfSilent +2
    MessageBox MB_ICONEXCLAMATION "Quit Glide from its tray menu and try again. No other program will be stopped."
    Abort
  ${EndIf}
  ReadRegStr $0 HKCU "${RUN}" "Glide"
  ${If} $0 == '"$INSTDIR\Glide.exe" --quiet'
    DeleteRegValue HKCU "${RUN}" "Glide"
  ${EndIf}
  Delete "$SMPROGRAMS\Glide ARAXYS\Glide.lnk"
  Delete "$SMPROGRAMS\Glide ARAXYS\Uninstall Glide.lnk"
  RMDir "$SMPROGRAMS\Glide ARAXYS"
  Delete "$INSTDIR\Glide.exe"
  Delete "$INSTDIR\GlidePanel.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\NativeCursor.cs"
  Delete "$INSTDIR\Stop-Glide.cmd"
  Delete "$INSTDIR\manifest.json"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Font-LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
  ${If} $0 == "$INSTDIR"
    DeleteRegKey HKCU "${UNINSTALL}"
  ${EndIf}
  ; Deliberately retain existing user preferences/data, not unrelated files.
SectionEnd
