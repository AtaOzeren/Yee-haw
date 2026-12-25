; The yeehaw-claude-<account> commands are files outside the install folder that start yeehaw.exe
; by its path. These steps keep them in step with the program. The accounts themselves are never
; touched, not even by the uninstaller.

; Writes the commands again after an update or in a new folder. Before the first account there is
; nothing to write, and a failure is left to `yeehaw doctor`.
!macro NSIS_HOOK_POSTINSTALL
  Push $0
  nsExec::Exec '"$INSTDIR\yeehaw.exe" doctor'
  Pop $0
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Push $0
  nsExec::Exec '"$INSTDIR\yeehaw.exe" remove-commands'
  Pop $0
  Pop $0
!macroend
