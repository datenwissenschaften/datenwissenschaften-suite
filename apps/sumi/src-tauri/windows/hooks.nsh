!macro NSIS_HOOK_POSTINSTALL
  Delete "$DESKTOP\${PRODUCTNAME}.lnk" ; Tauri puts one there after every silent install; the Start menu entry is enough
!macroend
