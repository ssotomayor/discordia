; One icon at the top level, no "Uninstall" entry and no folder: Windows offers
; Uninstall from the icon's context menu through the registry key just written.
Section "-Start Menu"
    CreateShortcut "$SMPROGRAMS\Gromi.lnk" "$INSTDIR\Gromi.exe"
    ExecWait '"$INSTDIR\Gromi.exe" --register-notifications' $0
    ${If} $0 != 0
        DetailPrint "Gromi notification registration will retry at startup."
    ${EndIf}
    Delete "$SMPROGRAMS\Gromi\Gromi.lnk"
    Delete "$SMPROGRAMS\Gromi\Uninstall Gromi.lnk"
    RMDir "$SMPROGRAMS\Gromi"
SectionEnd

; The generated uninstaller removes the folder, not a shortcut beside it.
Function un.onUninstSuccess
    Delete "$SMPROGRAMS\Gromi.lnk"
    RMDir "$SMPROGRAMS\Gromi"
FunctionEnd
