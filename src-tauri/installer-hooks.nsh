!macro NSIS_HOOK_POSTUNINSTALL
  ; Delete only Cattos Paper's own per-user Run entry.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Cattos Paper"
!macroend
