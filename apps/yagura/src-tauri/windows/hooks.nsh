; Yagura starts at logon in the tray (Run entry, HKLM for all users, HKCU per user).
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Run" "Yagura" '"$INSTDIR\DatenwissenschaftenYagura.exe" --hidden'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue SHCTX "Software\Microsoft\Windows\CurrentVersion\Run" "Yagura"
!macroend
