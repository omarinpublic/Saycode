; SayCode setup for Windows package managers (winget takes a setup program, not a script).
; Small: it runs the same install.ps1 as the website, for one fixed version, and adds an entry to remove it again.
;
;   makensis /DVERSION=3.0.0-beta.13 saycode-setup.nsi      (from this folder; writes saycode-setup-<version>.exe)
;
; Silent with /S. For the current user only, no administrator. Sign the result before giving it to anyone.
Unicode true
!ifndef VERSION
  !error "Give the version: makensis /DVERSION=3.0.0 saycode-setup.nsi"
!endif
Name "SayCode"
OutFile "saycode-setup-${VERSION}.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\SayCode"
SetCompressor /SOLID lzma
ShowInstDetails show
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SayCode"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section
  InitPluginsDir
  File "/oname=$PLUGINSDIR\install.ps1" "..\..\install.ps1"
  ; Signing in opens a browser, so it waits for the first start.
  System::Call 'kernel32::SetEnvironmentVariable(t "SAYCODE_NO_LOGIN", t "1")'
  System::Call 'kernel32::SetEnvironmentVariable(t "SAYCODE_FEED", t "https://download.getsaywork.com/saycode/${VERSION}/latest.json")'
  nsExec::ExecToLog '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\install.ps1"'
  Pop $0
  StrCmp $0 "0" installed
  DetailPrint "SayCode could not be installed ($0)."
  SetErrorLevel 2
  Abort
installed:
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${ENTRY}" "DisplayName" "SayCode"
  WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ENTRY}" "Publisher" "Saywork"
  WriteRegStr HKCU "${ENTRY}" "URLInfoAbout" "https://getsaywork.com"
  WriteRegStr HKCU "${ENTRY}" "DisplayIcon" "$INSTDIR\bin\saycode.exe"
  WriteRegStr HKCU "${ENTRY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${ENTRY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${ENTRY}" "NoModify" 1
  WriteRegDWORD HKCU "${ENTRY}" "NoRepair" 1
SectionEnd

; Removes the program. The person's chats and settings in %USERPROFILE%\.saycode stay.
Section "Uninstall"
  ; Only the folders the installer makes, by name: never the whole folder at a path read from somewhere.
  RMDir /r "$LOCALAPPDATA\SayCode\bin"
  RMDir /r "$LOCALAPPDATA\SayCode\companion"
  RMDir /r "$LOCALAPPDATA\SayCode\previous"
  Delete "$LOCALAPPDATA\SayCode\*.json"
  Delete "$LOCALAPPDATA\SayCode\install-id"
  Delete "$LOCALAPPDATA\SayCode\update.log"
  Delete "$LOCALAPPDATA\SayCode\*.lock"
  Delete "$LOCALAPPDATA\SayCode\uninstall.exe"
  RMDir "$LOCALAPPDATA\SayCode"
  nsExec::ExecToLog `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$$b = Join-Path $$env:LOCALAPPDATA 'SayCode\bin'; $$p = [Environment]::GetEnvironmentVariable('Path','User'); [Environment]::SetEnvironmentVariable('Path', (($$p -split ';' | Where-Object { $$_ -ne $$b }) -join ';'), 'User')"`
  Pop $0
  DeleteRegKey HKCU "${ENTRY}"
SectionEnd
