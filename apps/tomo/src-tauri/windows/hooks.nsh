; Tomo starts at logon (HKCU Run). It starts in test mode, every section off, until switched on in its pop-up.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Tomo" '"$INSTDIR\DatenwissenschaftenTomo.exe"'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Tomo"
!macroend
