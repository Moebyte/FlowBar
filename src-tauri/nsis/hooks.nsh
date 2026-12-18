!macro NSIS_HOOK_POSTUNINSTALL
  ; Remove FlowBar's config and traffic history (%APPDATA%\FlowBar)
  ; when the user chooses to delete app data during a real uninstall (not upgrade).
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\${PRODUCTNAME}"
  ${EndIf}
!macroend
