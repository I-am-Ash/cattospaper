; Start in the tray at sign-in. Users can turn it off in Settings or Task Manager > Startup apps.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Cattos Paper" '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Delete only Cattos Paper's own per-user Run entry.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Cattos Paper"
!macroend
