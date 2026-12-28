; Tomo starts at logon (Run entry, HKLM for all users, HKCU per user). It starts in test mode, every section off,
; until switched on in its pop-up.
; Installed for all users, Tomo also carries the suite's SYSTEM updater (crates/machine-update, built by
; `make dist` before the installers) and registers its task "\Datenwissenschaften\Suite Update".
!macro NSIS_HOOK_POSTINSTALL
  Delete "$DESKTOP\${PRODUCTNAME}.lnk" ; Tauri puts one there after every silent install; the Start menu entry is enough
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Run" "Tomo" '"$INSTDIR\DatenwissenschaftenTomo.exe"'
  ${If} $MultiUser.InstallMode == "AllUsers"
    File "/oname=$INSTDIR\suite-update.exe" "${__FILEDIR__}\..\..\..\..\target\release\suite-update.exe"
    ExecWait '"$INSTDIR\suite-update.exe" --register'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $MultiUser.InstallMode == "AllUsers"
  ${AndIf} $UpdateMode <> 1
    ExecWait '"$INSTDIR\suite-update.exe" --unregister'
    Delete "$INSTDIR\suite-update.exe"
    Delete "$INSTDIR\suite-update.exe.old"
    Delete "$INSTDIR\suite-update.log"
    Delete "$INSTDIR\suite-update.log.old"
    RMDir /r "$INSTDIR\updates"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue SHCTX "Software\Microsoft\Windows\CurrentVersion\Run" "Tomo"
!macroend
