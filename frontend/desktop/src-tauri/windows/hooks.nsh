; NSIS installer hooks, included by the Tauri-generated installer script
; through `bundle.windows.nsis.installerHooks` in `tauri.conf.json`.

; Removes the launch-at-startup entry the app registers in `src/autostart/`, so
; an uninstalled app is not started at sign-in.
;
; The app writes the per-user `Run` value and, when Task Manager has created
; the key, the `StartupApproved\Run` value of the same name, and never writes
; `HKLM`, so both `HKCU` values are deleted. Deleting a value that does not
; exist is harmless.
;
; The updater runs the previous uninstaller with `/UPDATE`, which sets
; `$UpdateMode` to 1, and the generated script calls this hook outside its own
; update guard. The deletion is therefore guarded here too, so an update keeps
; an opted-in installation registered.
;
; The keys and the value name must equal `RUN_KEY`, `STARTUP_APPROVED_KEY` and
; `AUTOSTART_ENTRY_NAME` in `src/autostart/`;
; `the_nsis_uninstall_hook_deletes_the_registered_entry_on_genuine_uninstall_only`
; in `src/autostart/run_key.rs` fails if they drift apart.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "insomniAPP"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "insomniAPP"
  ${EndIf}
!macroend
