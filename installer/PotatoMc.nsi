; PotatoMc per-user installer (no admin rights needed). Build: makensis PotatoMc.nsi
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.2.0"
!endif
!ifndef LOADER
  !define LOADER "WebView2Loader.dll"
!endif
!ifndef EXE
  !define EXE "potatomc.exe"
!endif

Name "PotatoMc"
OutFile "PotatoMc-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\PotatoMc"
InstallDirRegKey HKCU "Software\PotatoMc" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "PotatoMc ${VERSION}"

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\potatomc.exe"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "German"

Section "PotatoMc" SecMain
  SetOutPath "$INSTDIR"
  File "/oname=potatomc.exe" "${EXE}"
  File "/oname=WebView2Loader.dll" "${LOADER}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\PotatoMc"
  CreateShortcut "$SMPROGRAMS\PotatoMc\PotatoMc.lnk" "$INSTDIR\potatomc.exe"
  CreateShortcut "$DESKTOP\PotatoMc.lnk" "$INSTDIR\potatomc.exe"

  WriteRegStr HKCU "Software\PotatoMc" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc" "DisplayName" "PotatoMc"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc" "Publisher" "Craftou"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc" "DisplayIcon" "$INSTDIR\potatomc.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc" "NoModify" 1

  ; WebView2 runtime (ships with Windows 11 and updated Windows 10). Install only if missing.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $0 == ""
    DetailPrint "Downloading Microsoft WebView2 runtime..."
    nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri https://go.microsoft.com/fwlink/p/?LinkId=2124703 -OutFile $$env:TEMP\MicrosoftEdgeWebview2Setup.exe"'
    ExecWait '"$TEMP\MicrosoftEdgeWebview2Setup.exe" /silent /install'
    Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
  ${EndIf}
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\potatomc.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\PotatoMc\PotatoMc.lnk"
  RMDir "$SMPROGRAMS\PotatoMc"
  Delete "$DESKTOP\PotatoMc.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PotatoMc"
  DeleteRegKey HKCU "Software\PotatoMc"
  ; user data in %APPDATA%\PotatoMc (worlds, mods, settings) is intentionally kept
SectionEnd
