; ============================================================================
; A Project by Studio DLLusion (https://www.dllusion.com)
; Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
;
; Created for the free community, against corporate exploitation.
; Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
; and the official YouTube channel link must remain intact and unaltered
; in all copies and derivative works.
; ============================================================================

; NSIS installer script for SaveThePlan (per-user install, no admin required).
; Required compiler defines:
;   APP_VERSION   Semantic version (e.g. 1.2.0)
;   EXE_PATH      Absolute path to savetheplan.exe
;   ICON_PATH     Absolute path to backend\icons\icon.ico
;   LICENSE_PATH  Absolute path to LICENSE
;   NOTICE_PATH   Absolute path to NOTICE
;   OUT_FILE      Absolute output path for SaveThePlan-Setup.exe

!ifndef APP_VERSION | EXE_PATH | ICON_PATH | LICENSE_PATH | NOTICE_PATH | OUT_FILE
  !error "Missing required define(s): APP_VERSION, EXE_PATH, ICON_PATH, LICENSE_PATH, NOTICE_PATH, OUT_FILE"
!endif

Unicode True
SetCompressor /SOLID lzma
RequestExecutionLevel user

!define APP_NAME "SaveThePlan"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SaveThePlan"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\SaveThePlan"
InstallDirRegKey HKCU "${UNINSTALL_REG_KEY}" "InstallLocation"
BrandingText "Studio DLLusion (.keng) · www.dllusion.com"

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "SaveThePlan Setup"
VIAddVersionKey "CompanyName" "Studio DLLusion (.keng)"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng"
VIAddVersionKey "FileDescription" "SaveThePlan Installer"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"

!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\savetheplan.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(STR_FINISH_RUN)"
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(STR_UNINST_CONFIRM)"

; Installer pages
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENSE_PATH}"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

; Uninstaller pages
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Languages must be declared after pages and before LangString entries
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "German"

LangString STR_SEC_CORE ${LANG_ENGLISH} "SaveThePlan Application (required)"
LangString STR_SEC_CORE ${LANG_GERMAN} "SaveThePlan-Anwendung (erforderlich)"

LangString STR_DESC_CORE ${LANG_ENGLISH} "Installs SaveThePlan, license notices, Start Menu shortcuts, and the uninstaller."
LangString STR_DESC_CORE ${LANG_GERMAN} "Installiert SaveThePlan, Lizenzhinweise, Startmenü-Verknüpfungen und das Deinstallationsprogramm."

LangString STR_SEC_DESKTOP ${LANG_ENGLISH} "Desktop Shortcut"
LangString STR_SEC_DESKTOP ${LANG_GERMAN} "Desktop-Verknüpfung"

LangString STR_DESC_DESKTOP ${LANG_ENGLISH} "Creates a SaveThePlan shortcut on your Desktop."
LangString STR_DESC_DESKTOP ${LANG_GERMAN} "Erstellt eine SaveThePlan-Verknüpfung auf dem Desktop."

LangString STR_FINISH_RUN ${LANG_ENGLISH} "Launch SaveThePlan"
LangString STR_FINISH_RUN ${LANG_GERMAN} "SaveThePlan jetzt starten"

LangString STR_UNINST_CONFIRM ${LANG_ENGLISH} "SaveThePlan will be removed from the folder below. Your local vaults and notes in %LOCALAPPDATA%\SaveThePlan remain untouched."
LangString STR_UNINST_CONFIRM ${LANG_GERMAN} "SaveThePlan wird aus dem folgenden Ordner entfernt. Deine lokalen Vaults und Notizen in %LOCALAPPDATA%\SaveThePlan bleiben vollständig erhalten."

LangString STR_APP_RUNNING ${LANG_ENGLISH} "SaveThePlan appears to be running. Please close SaveThePlan and click Retry to continue."
LangString STR_APP_RUNNING ${LANG_GERMAN} "SaveThePlan scheint noch zu laufen. Bitte schließe SaveThePlan und klicke auf Wiederholen."

LangString STR_WEBVIEW2_MISSING ${LANG_ENGLISH} "Microsoft Edge WebView2 Runtime was not detected on this PC. SaveThePlan requires WebView2 (preinstalled on Windows 11 and most Windows 10 systems) to run."
LangString STR_WEBVIEW2_MISSING ${LANG_GERMAN} "Die Microsoft Edge WebView2 Runtime wurde nicht gefunden. SaveThePlan benötigt WebView2 (auf Windows 11 und den meisten Windows-10-Systemen vorinstalliert), um zu starten."

LangString STR_64BIT_REQUIRED ${LANG_ENGLISH} "SaveThePlan requires a 64-bit version of Windows 10 or Windows 11."
LangString STR_64BIT_REQUIRED ${LANG_GERMAN} "SaveThePlan benötigt eine 64-Bit-Version von Windows 10 oder Windows 11."

Function .onInit
  ${IfNot} ${RunningX64}
    ${IfNot} ${Silent}
      MessageBox MB_OK|MB_ICONSTOP "$(STR_64BIT_REQUIRED)"
    ${EndIf}
    Abort
  ${EndIf}
FunctionEnd

; Verifies that an existing savetheplan.exe in $INSTDIR is not locked by a running process.
Function EnsureNotRunning
  IfFileExists "$INSTDIR\savetheplan.exe" 0 done_check
  retry_loop:
    ClearErrors
    FileOpen $0 "$INSTDIR\savetheplan.exe" a
    ${If} ${Errors}
      ${If} ${Silent}
        Abort
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(STR_APP_RUNNING)" IDRETRY retry_loop
      Abort
    ${Else}
      FileClose $0
    ${EndIf}
  done_check:
FunctionEnd

Function un.EnsureNotRunning
  IfFileExists "$INSTDIR\savetheplan.exe" 0 done_check
  retry_loop:
    ClearErrors
    FileOpen $0 "$INSTDIR\savetheplan.exe" a
    ${If} ${Errors}
      ${If} ${Silent}
        Abort
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(STR_APP_RUNNING)" IDRETRY retry_loop
      Abort
    ${Else}
      FileClose $0
    ${EndIf}
  done_check:
FunctionEnd

; Offline-only check for Microsoft Edge WebView2 Runtime; informs the user without network requests.
Function CheckWebView2
  ${If} ${Silent}
    Return
  ${EndIf}

  ClearErrors
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 != ""
    Return
  ${EndIf}

  ClearErrors
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 != ""
    Return
  ${EndIf}

  ClearErrors
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 != ""
    Return
  ${EndIf}

  MessageBox MB_OK|MB_ICONINFORMATION "$(STR_WEBVIEW2_MISSING)"
FunctionEnd

Section "$(STR_SEC_CORE)" SecCore
  SectionIn RO

  Call EnsureNotRunning

  SetOutPath "$INSTDIR"
  File "/oname=savetheplan.exe" "${EXE_PATH}"
  File "/oname=LICENSE.txt" "${LICENSE_PATH}"
  File "/oname=NOTICE.txt" "${NOTICE_PATH}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\SaveThePlan"
  CreateShortcut "$SMPROGRAMS\SaveThePlan\SaveThePlan.lnk" "$INSTDIR\savetheplan.exe" "" "$INSTDIR\savetheplan.exe" 0
  CreateShortcut "$SMPROGRAMS\SaveThePlan\Uninstall SaveThePlan.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0

  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "Publisher" "Studio DLLusion (.keng)"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "URLInfoAbout" "https://www.dllusion.com"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "HelpLink" "https://github.com/OfficialDLLusion/SaveThePlan"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayIcon" "$INSTDIR\savetheplan.exe,0"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "QuietUninstallString" "$\"$INSTDIR\Uninstall.exe$\" /S"
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "EstimatedSize" "$0"

  Call CheckWebView2
SectionEnd

Section "$(STR_SEC_DESKTOP)" SecDesktop
  SetOutPath "$INSTDIR"
  CreateShortcut "$DESKTOP\SaveThePlan.lnk" "$INSTDIR\savetheplan.exe" "" "$INSTDIR\savetheplan.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "$(STR_DESC_CORE)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "$(STR_DESC_DESKTOP)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Call un.EnsureNotRunning

  ; Move CWD out of $INSTDIR so RMDir can remove the installation folder cleanly.
  SetOutPath "$TEMP"

  Delete "$INSTDIR\savetheplan.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\SaveThePlan\SaveThePlan.lnk"
  Delete "$SMPROGRAMS\SaveThePlan\Uninstall SaveThePlan.lnk"
  RMDir "$SMPROGRAMS\SaveThePlan"

  Delete "$DESKTOP\SaveThePlan.lnk"

  DeleteRegKey HKCU "${UNINSTALL_REG_KEY}"
SectionEnd
