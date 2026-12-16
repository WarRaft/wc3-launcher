; The Windows installer (NSIS 3, made by installer.sh): for the user alone,
; no administrator: %LOCALAPPDATA%\Programs\Warcraft III Launcher, the
; launcher (the game, wc3-run, in it), a Start menu shortcut (a desktop one if
; asked), the uninstaller in Settings > Apps. /S /R: silent, the launcher
; started after (the launcher's own update). The settings (%APPDATA%\wc3)
; stay: other wc3 tools read them too.
;
; Given by installer.sh: VERSION, LAUNCHER (the .exe), OUT.

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define ID "org.warraft.Launcher"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${ID}"

Name "Warcraft III"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Warcraft III Launcher"
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"
BrandingText "WarRaft"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Warcraft III Launcher"
VIAddVersionKey "CompanyName" "WarRaft"
VIAddVersionKey "FileDescription" "Warcraft III Launcher setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "CC0"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!define MUI_ICON "..\icon\launcher.ico"
!define MUI_UNICON "..\icon\launcher.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\wc3-launcher.exe"
; The "readme" box: the desktop shortcut, asked (off).
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(Desktop)"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopShortcut
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The system's language: English first (the fallback), then the launcher's
; Russian, and Ukrainian and Belarusian (NSIS has them).
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Ukrainian"
!insertmacro MUI_LANGUAGE "Belarusian"
LangString Desktop ${LANG_ENGLISH} "Create a desktop shortcut"
LangString Desktop ${LANG_RUSSIAN} "Создать ярлык на рабочем столе"
LangString Desktop ${LANG_UKRAINIAN} "Створити ярлик на робочому столі"
LangString Desktop ${LANG_BELARUSIAN} "Стварыць ярлык на працоўным стале"

; /R: the launcher started again after a silent install (an update).
Function .onInstSuccess
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/R" $1
    IfErrors +2
    Exec '"$INSTDIR\wc3-launcher.exe"'
FunctionEnd

Function DesktopShortcut
    CreateShortcut "$DESKTOP\Warcraft III.lnk" "$INSTDIR\wc3-launcher.exe"
FunctionEnd

Section
    SetOutPath "$INSTDIR"
    ; An update (the launcher's, update.rs: /S /R): the launcher that
    ; started it ends meanwhile; its file free in 10 s at most.
    StrCpy $2 0
    wait:
    ClearErrors
    Delete "$INSTDIR\wc3-launcher.exe"
    IfErrors 0 free
    IntOp $2 $2 + 1
    IntCmp $2 50 free
    Sleep 200
    Goto wait
    free:
    File "/oname=wc3-launcher.exe" "${LAUNCHER}"
    ; Beside it up to 0.0.19.
    Delete "$INSTDIR\wc3-run.exe"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Warcraft III.lnk" "$INSTDIR\wc3-launcher.exe"

    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Warcraft III Launcher"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\wc3-launcher.exe"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL}" "Publisher" "WarRaft"
    WriteRegStr HKCU "${UNINSTALL}" "URLInfoAbout" "https://warraft.org"
    WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
    ; The size Settings shows, in KB.
    SectionGetSize 0 $0
    WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\wc3-launcher.exe"
    Delete "$INSTDIR\wc3-run.exe"
    Delete "$INSTDIR\uninstall.exe"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\Warcraft III.lnk"
    Delete "$DESKTOP\Warcraft III.lnk"
    DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
