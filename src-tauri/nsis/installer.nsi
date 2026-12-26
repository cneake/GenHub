;---------------------------------
; GenHub Custom NSIS Installer - dark modern theme
; Based on Tauri default template
;---------------------------------
Unicode true
ManifestDPIAware true
{{#if signed_plugins_path}}
ManifestDPIAwareness {{signed_plugins_path}}
{{/if}}

SetCompressor {{compression}}

; Ensure NSIS can find Tauri's custom plugins (nsis_tauri_utils)
!addplugindir "C:\Users\Administrator\AppData\Local\tauri\NSIS\Plugins\x86-unicode"
!addplugindir "C:\Users\Administrator\AppData\Local\tauri\NSIS\Plugins\x86-unicode\additional"

!include MUI2.nsh
!include FileFunc.nsh
!include x64.nsh
!include WordFunc.nsh
!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"
!include "utils.nsh"
!include "FileAssociation.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!include "StrFunc.nsh"
${StrCase}
${StrLoc}

!define WEBVIEW2APPGUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define LICENSE "{{license}}"
!define INSTALLERICON "{{installer_icon}}"
!define SIDEBARIMAGE "{{sidebar_image}}"
!define HEADERIMAGE "{{header_image}}"
!define UNINSTALLERICON "{{uninstaller_icon}}"
!define UNINSTALLERHEADERIMAGE "{{uninstaller_header_image}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ADDITIONALPLUGINSPATH "{{additional_plugins_path}}"
!define ALLOWDOWNGRADES "{{allow_downgrades}}"
!define DISPLAYLANGUAGESELECTOR "{{display_language_selector}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define WEBVIEW2BOOTSTRAPPERPATH "{{webview2_bootstrapper_path}}"
!define WEBVIEW2INSTALLERPATH "{{webview2_installer_path}}"
!define MINIMUMWEBVIEW2VERSION "{{minimum_webview2_version}}"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define STARTMENUFOLDER "{{start_menu_folder}}"
!define PLACEHOLDER_INSTALL_DIR "placeholder\${PRODUCTNAME}"

; ---- Dark modern theme (matches GenHub launch page #0a0a0f) ----
!define MUI_BGCOLOR 0x0a0a0f
!define MUI_TEXTCOLOR 0xE6EAF2
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "${HEADERIMAGE}"
!define MUI_HEADERIMAGE_BITMAP_NOSTRETCH
!define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADER_TRANSPARENT_TEXT

!define WELCOME_BG "D:\\codexhubcn\\cc-switch-clone\\src-tauri\\nsis\\brand-welcome-bg.bmp"
!define FINISH_BG "D:\\codexhubcn\\cc-switch-clone\\src-tauri\\nsis\\brand-finish-bg.bmp"

; Pack our custom launch-page background images into the installer archive
ReserveFile "${WELCOME_BG}"
ReserveFile "${FINISH_BG}"

!define MUI_CUSTOMFUNCTION_GUIINIT GuiInit

; ---- Installer hooks ----
{{#if installer_hooks}}
!include "{{installer_hooks}}"
{{/if}}

; ==================== Global Variables ====================
Var PassiveMode
Var UpdateMode
Var NoShortcutMode
Var WixMode
Var OldMainBinaryName
Var ReinstallPageCheck
Var AppStartMenuFolder
Var DeleteAppDataCheckbox
Var DeleteAppDataCheckboxState

; Custom launch-page page handles & state
Var WelcomeBitmap
Var FinishBitmap
Var FinishRunCheckbox
Var FinishRunCheckboxState

; ==================== Installer Info ====================
Name "${PRODUCTNAME}"
BrandingText "${COPYRIGHT}"
OutFile "${OUTFILE}"
InstallDir "${PLACEHOLDER_INSTALL_DIR}"

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

; ==================== Execution Level ====================
!if "${INSTALLMODE}" == "perMachine"
  RequestExecutionLevel admin
!endif

!if "${INSTALLMODE}" == "currentUser"
  RequestExecutionLevel user
!endif

!if "${INSTALLMODE}" == "both"
  !define MULTIUSER_MUI
  !define MULTIUSER_INSTALLMODE_INSTDIR "${PRODUCTNAME}"
  !define MULTIUSER_INSTALLMODE_COMMANDLINE
  !if "${ARCH}" == "x64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !else if "${ARCH}" == "arm64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !endif
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${UNINSTKEY}"
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "CurrentUser"
  !define MULTIUSER_INSTALLMODEPAGE_SHOWUSERNAME
  !define MULTIUSER_INSTALLMODE_FUNCTION RestorePreviousInstallLocation
  !define MULTIUSER_EXECUTIONLEVEL Highest
  !include MultiUser.nsh
!endif

; ==================== GUI init: enlarge window ====================
Function GuiInit
  ; Enlarge the installer window from default ~506x314 to 740x520
  System::Call 'user32::GetWindowRect(i $HWNDPARENT, t .r0) i .r1'
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i 0, i 0, i 740, i 520, i 0x0020 | 0x0040) i .r1'
  ; Dark background for the parent dialog
  SetCtlColors $HWNDPARENT 0xEDE4E4 0x000f0a0a
FunctionEnd

; ==================== Dark theme page handler ====================
Function DarkPageShow
  ; Parent window background (#0a0a0f in BGR)
  SetCtlColors $HWNDPARENT 0xEDE4E4 0x000f0a0a

  ; Next (1) / Back (2) / Cancel (3) buttons (BGR colors)
  GetDlgItem $0 $HWNDPARENT 1
  GetDlgItem $1 $HWNDPARENT 2
  GetDlgItem $2 $HWNDPARENT 3
  ${If} $0 != 0
    SetCtlColors $0 0x000000 0x00fff000  ; cyan #00f0ff bg, black text
  ${EndIf}
  ${If} $1 != 0
    SetCtlColors $1 0xB8C2D4 0x00191111  ; dark #111119 bg
  ${EndIf}
  ${If} $2 != 0
    SetCtlColors $2 0xB8C2D4 0x00191111
  ${EndIf}

  ; Static labels / checkboxes inside the page (child window)
  FindWindow $3 "#32770" "" $HWNDPARENT
  ${If} $3 != 0
    SetCtlColors $3 0xEDE4E4 0x000f0a0a
  ${EndIf}
FunctionEnd

; ==================== MUI2 Page Definitions ====================
!define MUI_PAGE_CUSTOMFUNCTION_SHOW DarkPageShow

; Launch-page styled custom welcome page
Page custom WelcomePage WelcomePageLeave

!if "${LICENSE}" != ""
  !insertmacro MUI_PAGE_LICENSE "${LICENSE}"
!endif

!if "${INSTALLMODE}" == "both"
  !insertmacro MULTIUSER_PAGE_INSTALLMODE
!endif

Page custom PageReinstall PageLeaveReinstall

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_STARTMENU Application $AppStartMenuFolder
!insertmacro MUI_PAGE_INSTFILES

; --- Launch-page styled custom finish page ---
Page custom FinishPage FinishPageLeave

; --- Uninstaller pages ---
!define MUI_UNPAGE_CUSTOMFUNCTION_SHOW un.DarkPageShow
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES


; ==================== Section: Early Checks ====================
Section EarlyChecks
  !if "${ALLOWDOWNGRADES}" == "false"
  ${If} ${Silent}
    ${If} $R0 = -1
      System::Call 'kernel32::AttachConsole(i -1)i.r0'
      ${If} $0 <> 0
        System::Call 'kernel32::GetStdHandle(i -11)i.r0'
        System::call 'kernel32::SetConsoleTextAttribute(i r0, i 0x0004)'
        FileWrite $0 "$(silentDowngrades)"
      ${EndIf}
      Abort
    ${EndIf}
  ${EndIf}
  !endif
SectionEnd

; ==================== Section: WebView2 ====================
Section WebView2
  ; 检查 WebView2 是否已安装，已安装则跳过本段
  ${If} ${RunningX64}
    ReadRegStr $4 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${Else}
    ReadRegStr $4 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}
  ${If} $4 == ""
    ReadRegStr $4 HKCU "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}

  ${If} $4 == ""
    ; WebView2 未安装，按需安装
    ${If} $UpdateMode <> 1
      !if "${INSTALLWEBVIEW2MODE}" == "downloadBootstrapper"
        Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        DetailPrint "$(webview2Downloading)"
        NSISdl::download "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        Pop $0
        ${If} $0 == "success"
          DetailPrint "$(webview2DownloadSuccess)"
        ${Else}
          DetailPrint "$(webview2DownloadError)"
          Abort "$(webview2AbortError)"
        ${EndIf}
        StrCpy $6 "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        Goto install_webview2
      !endif

      !if "${INSTALLWEBVIEW2MODE}" == "embedBootstrapper"
        Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        File "/oname=$TEMP\MicrosoftEdgeWebview2Setup.exe" "${WEBVIEW2BOOTSTRAPPERPATH}"
        DetailPrint "$(installingWebview2)"
        StrCpy $6 "$TEMP\MicrosoftEdgeWebview2Setup.exe"
        Goto install_webview2
      !endif

      !if "${INSTALLWEBVIEW2MODE}" == "offlineInstaller"
        Delete "$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe"
        File "/oname=$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe" "${WEBVIEW2INSTALLERPATH}"
        DetailPrint "$(installingWebview2)"
        StrCpy $6 "$TEMP\MicrosoftEdgeWebView2RuntimeInstaller.exe"
        Goto install_webview2
      !endif

      Goto webview2_done

      install_webview2:
        DetailPrint "$(installingWebview2)"
        ; $6 保存 WebView2 安装程序路径
        ExecWait "$6 ${WEBVIEW2INSTALLERARGS} /install" $1
        ${If} $1 = 0
          DetailPrint "$(webview2InstallSuccess)"
        ${Else}
          DetailPrint "$(webview2InstallError)"
          Abort "$(webview2AbortError)"
        ${EndIf}
      webview2_done:
    ${EndIf}
  ${Else}
    !if "${MINIMUMWEBVIEW2VERSION}" != ""
      ${VersionCompare} "${MINIMUMWEBVIEW2VERSION}" "$4" $R0
      ${If} $R0 = 1
        update_webview:
          DetailPrint "$(installingWebview2)"
          ${If} ${RunningX64}
            ReadRegStr $R1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate" "path"
          ${Else}
            ReadRegStr $R1 HKLM "SOFTWARE\Microsoft\EdgeUpdate" "path"
          ${EndIf}
          ${If} $R1 == ""
            ReadRegStr $R1 HKCU "SOFTWARE\Microsoft\EdgeUpdate" "path"
          ${EndIf}
          ${If} $R1 != ""
            ExecWait `"$R1" /install appguid=${WEBVIEW2APPGUID}&needsadmin=true` $1
            ${If} $1 = 0
              DetailPrint "$(webview2InstallSuccess)"
            ${Else}
              MessageBox MB_ICONEXCLAMATION|MB_ABORTRETRYIGNORE "$(webview2InstallError)" IDIGNORE ignore IDRETRY update_webview
              Quit
              ignore:
            ${EndIf}
          ${EndIf}
      ${EndIf}
    !endif
  ${EndIf}
SectionEnd

; ==================== Section: Install ====================
Section Install
  SetOutPath $INSTDIR

  !ifmacrodef NSIS_HOOK_PREINSTALL
    !insertmacro NSIS_HOOK_PREINSTALL
  !endif

  ; Check if app is running
  !insertmacro CheckIfAppIsRunning "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Copy main binary
  File "${MAINBINARYSRCPATH}"

  ; Copy resources
  {{#each resources_dirs}}
    CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
    File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}

  ; Copy external binaries
  {{#each binaries}}
    File /a "/oname={{this}}" "{{no-escape @key}}"
  {{/each}}

  ; File associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      !insertmacro APP_ASSOCIATE "{{ext}}" "{{or association.name ext}}" "{{association-description association.description ext}}" "$INSTDIR\${MAINBINARYNAME}.exe,0" "Open with ${PRODUCTNAME}" "$INSTDIR\${MAINBINARYNAME}.exe $\"%1$\""
    {{/each}}
  {{/each}}

  ; Deep link protocols
  {{#each deep_link_protocols as |protocol| ~}}
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "" "URL:{{protocol}}"
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "URL Protocol" ""
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  {{/each}}

  ; Create uninstaller
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Save install location
  WriteRegStr SHCTX "${MANUPRODUCTKEY}" "" $INSTDIR

  ; Register in Add/Remove Programs
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr SHCTX "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" "1"
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoRepair" "1"

  ; Calculate and write estimated size
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD SHCTX "${UNINSTKEY}" "EstimatedSize" "$0"

  ; Create shortcuts
  !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
    Call CreateOrUpdateStartMenuShortcut
  !insertmacro MUI_STARTMENU_WRITE_END

  ; Desktop shortcut
  Call CreateOrUpdateDesktopShortcut

  !ifmacrodef NSIS_HOOK_POSTINSTALL
    !insertmacro NSIS_HOOK_POSTINSTALL
  !endif

  ; Auto-close in passive mode
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

; ==================== Uninstall Section ====================
Section Uninstall
  !ifmacrodef NSIS_HOOK_PREUNINSTALL
    !insertmacro NSIS_HOOK_PREUNINSTALL
  !endif

  !insertmacro CheckIfAppIsRunning "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Delete all files
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  {{#each resources}}
  Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  Delete "$INSTDIR\\{{this}}"
  {{/each}}

  ; Remove file associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      !insertmacro APP_UNASSOCIATE "{{ext}}" "{{or association.name ext}}"
    {{/each}}
  {{/each}}

  ; Remove deep links
  {{#each deep_link_protocols as |protocol| ~}}
    DeleteRegKey SHCTX "Software\Classes\\{{protocol}}"
  {{/each}}

  ; Delete uninstaller
  Delete "$INSTDIR\uninstall.exe"

  ; Remove directories
  {{#each resources_ancestors}}
  RMDir /REBOOTOK "$INSTDIR\\{{this}}"
  {{/each}}
  RMDir "$INSTDIR"

  ; Remove shortcuts
  ${If} $UpdateMode <> 1
    !insertmacro MUI_STARTMENU_GETFOLDER Application $AppStartMenuFolder
    ${If} $AppStartMenuFolder != ""
      RMDir /r "$SMPROGRAMS\$AppStartMenuFolder"
    ${EndIf}
    Delete "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}

  ; Remove registry
  DeleteRegKey SHCTX "${UNINSTKEY}"

  ; Remove auto-start
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  ${EndIf}

  ; Remove app data
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"
    SetShellVarContext current
    RmDir /r "$APPDATA\${BUNDLEID}"
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
  ${EndIf}

  !ifmacrodef NSIS_HOOK_POSTUNINSTALL
    !insertmacro NSIS_HOOK_POSTUNINSTALL
  !endif

  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd


; ==================== Language Support ====================
{{#each languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
{{/each}}
!insertmacro MUI_RESERVEFILE_LANGDLL

{{#each language_files}}
  !include "{{this}}"
{{/each}}


; ==================== Functions ====================

Function .onInit
  ${GetOptions} $CMDLINE "/P" $PassiveMode
  ${GetOptions} $CMDLINE "/NS" $NoShortcutMode
  ${GetOptions} $CMDLINE "/UPDATE" $UpdateMode

  !if "${DISPLAYLANGUAGESELECTOR}" == "true"
    !insertmacro MUI_LANGDLL_DISPLAY
  !endif

  !insertmacro SetContext

  ${If} $INSTDIR == "${PLACEHOLDER_INSTALL_DIR}"
    !if "${INSTALLMODE}" == "perMachine"
      !if "${ARCH}" == "x64"
        StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
      !else if "${ARCH}" == "arm64"
        StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
      !else
        StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
      !endif
    !else if "${INSTALLMODE}" == "currentUser"
      StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"
    !endif
    Call RestorePreviousInstallLocation
  ${EndIf}

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_INIT
  !endif
FunctionEnd

Function PageReinstall
  ; Check for WiX migration
  SetRegView 64
  ReadRegStr $R5 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "DisplayVersion"
  SetRegView 32
  ReadRegStr $R6 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "DisplayVersion"
  ${If} $R5 == ""
  ${AndIf} $R6 == ""
    StrCpy $WixMode 0
  ${Else}
    StrCpy $WixMode 1
  ${EndIf}

  ; Check existing NSIS installation
  ReadRegStr $R0 SHCTX "${UNINSTKEY}" "DisplayVersion"
  StrCpy $R4 $R0

  ; Version comparison
  nsis_tauri_utils::SemverCompare "$R0" "${VERSION}"
  Pop $R0
  StrCpy $R0 $R0

  ; Create reinstall page UI
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateRadioButton} 0 5u 100% 10u "$(uninstallBeforeInstalling)"
  Pop $R2
  ${NSD_AddStyle} $R2 ${WS_GROUP}
  ${NSD_OnClick} $R2 PageReinstallUpdateSelection
  ${NSD_CreateRadioButton} 0 20u 100% 10u "$(dontUninstall)"
  Pop $R3
  ${NSD_OnClick} $R3 PageReinstallUpdateSelection
  ${NSD_SetState} $R2 ${BST_CHECKED}
  StrCpy $ReinstallPageCheck 1
  nsDialogs::Show
FunctionEnd

Function PageReinstallUpdateSelection
  Pop $R1
  ${NSD_GetState} $R2 $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $ReinstallPageCheck 1
  ${Else}
    StrCpy $ReinstallPageCheck 2
  ${EndIf}
FunctionEnd

Function PageLeaveReinstall
  ${If} $WixMode = 1
    ExecWait 'MsiExec.exe /x$(WixProductCode) /passive'
    Goto reinst_done
  ${EndIf}

  ${If} $R0 = "1"
    ; Upgrading
    ${If} $ReinstallPageCheck = 1
      ; Uninstall first
      ExecWait '"$INSTDIR\uninstall.exe" /P'
      Goto reinst_done
    ${Else}
      Goto reinst_done
    ${EndIf}
  ${ElseIf} $R0 = "0"
    ; Same version
    ${If} $ReinstallPageCheck = 1
      ExecWait '"$INSTDIR\uninstall.exe" /P'
      Goto reinst_done
    ${Else}
      Goto reinst_done
    ${EndIf}
  ${ElseIf} $R0 = "-1"
    ; Downgrade
    !if "${ALLOWDOWNGRADES}" == "true"
      ${If} $ReinstallPageCheck = 1
        ExecWait '"$INSTDIR\uninstall.exe" /P'
        Goto reinst_done
      ${EndIf}
    !else
      ${If} $ReinstallPageCheck = 1
        ExecWait '"$INSTDIR\uninstall.exe" /P'
        Goto reinst_done
      ${Else}
        MessageBox MB_ICONEXCLAMATION|MB_OK "$(dontUninstallDowngrade)"
        Abort
      ${EndIf}
    !endif
  ${EndIf}
  reinst_done:
FunctionEnd

Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
FunctionEnd

Function .onInstSuccess
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetOptions} $CMDLINE "/R" $R0
    ${IfNot} ${Errors}
      ${GetOptions} $CMDLINE "/ARGS" $R0
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" "$R0"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  !insertmacro SetContext
  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_UNINIT
  !endif
  !insertmacro MUI_UNGETLANGUAGE
  ${GetOptions} $CMDLINE "/P" $PassiveMode
  ${GetOptions} $CMDLINE "/UPDATE" $UpdateMode
FunctionEnd

Function un.ConfirmShow
  ${NSD_CreateCheckbox} 120u 80u 80% 10u "$(deleteAppData)"
  Pop $DeleteAppDataCheckbox
  ${NSD_SetState} $DeleteAppDataCheckbox ${BST_UNCHECKED}
FunctionEnd

Function un.ConfirmLeave
  SendMessage $DeleteAppDataCheckbox ${BM_GETCHECK} 0 0 $DeleteAppDataCheckboxState
FunctionEnd

Function RestorePreviousInstallLocation
  ReadRegStr $4 SHCTX "${MANUPRODUCTKEY}" ""
  StrCmp $4 "" +2 0
    StrCpy $INSTDIR $4
FunctionEnd

Function Skip
  Abort
FunctionEnd

Function SkipIfPassive
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
FunctionEnd

Function un.SkipIfPassive
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
FunctionEnd

Function ShowInstallingPage
  ; Nothing special needed, just the default MUI install files page
FunctionEnd

Function CreateOrUpdateStartMenuShortcut
  !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
    CreateDirectory "$SMPROGRAMS\$AppStartMenuFolder"
    CreateShortcut "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
  !insertmacro MUI_STARTMENU_WRITE_END
FunctionEnd

Function CreateOrUpdateDesktopShortcut
  ${If} $UpdateMode == 1
  ${OrIf} $NoShortcutMode == 1
    Return
  ${EndIf}
  CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
FunctionEnd

; ---- uninstall dark handler ----
Function un.DarkPageShow
  SetCtlColors $HWNDPARENT 0xEDE4E4 0x000f0a0a
  GetDlgItem $0 $HWNDPARENT 1
  GetDlgItem $1 $HWNDPARENT 2
  GetDlgItem $2 $HWNDPARENT 3
  ${If} $1 != 0
    SetCtlColors $1 0x000000 0x00fff000
  ${EndIf}
  ${If} $2 != 0
    SetCtlColors $2 0x967a7a 0x00191111
  ${EndIf}
  ${If} $0 != 0
    SetCtlColors $0 0x967a7a 0x00191111
  ${EndIf}
  FindWindow $3 "#32770" "" $HWNDPARENT
  ${If} $3 != 0
    SetCtlColors $3 0xEDE4E4 0x000f0a0a
  ${EndIf}
FunctionEnd

; ==================== Launch-page custom welcome page ====================
Function WelcomePage
  ; Extract the packed background image to the plugin temp dir so nsDialogs can load it
  InitPluginsDir
  File /oname=$PLUGINSDIR\brand-welcome-bg.bmp "${WELCOME_BG}"

  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  ; Page background dark (#0a0a0f)
  SetCtlColors $0 0xEDE4E4 0x000f0a0a

  ; Full-page background bitmap, centered (cropped if page aspect differs)
  ${NSD_CreateBitmap} 0 0 100% 100% "$PLUGINSDIR\brand-welcome-bg.bmp"
  Pop $WelcomeBitmap
  ${NSD_AddStyle} $WelcomeBitmap ${SS_CENTERIMAGE}

  ; Apply dark styling to the wizard buttons
  Call DarkPageShow

  ; Rename the default "Next" button to "下一步"
  GetDlgItem $1 $HWNDPARENT 1
  ${If} $1 != 0
    System::Call 'user32::SetWindowTextW(i r1, t "下一步") i .r0'
  ${EndIf}

  nsDialogs::Show
FunctionEnd

Function WelcomePageLeave
  ; Nothing to validate; proceed to directory/install-mode pages
FunctionEnd

; ==================== Launch-page custom finish page ====================
Function FinishPage
  InitPluginsDir
  File /oname=$PLUGINSDIR\brand-finish-bg.bmp "${FINISH_BG}"

  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  SetCtlColors $0 0xEDE4E4 0x000f0a0a

  ${NSD_CreateBitmap} 0 0 100% 100% "$PLUGINSDIR\brand-finish-bg.bmp"
  Pop $FinishBitmap
  ${NSD_AddStyle} $FinishBitmap ${SS_CENTERIMAGE}

  ; "Run GenHub" checkbox near bottom center (above wizard buttons)
  ${NSD_CreateCheckbox} 30u 78% 40% 10u "立即运行 GenHub"
  Pop $FinishRunCheckbox
  ${NSD_SetState} $FinishRunCheckbox ${BST_CHECKED}

  Call DarkPageShow

  ; Rename the default "Next" button to "完成"
  GetDlgItem $1 $HWNDPARENT 1
  ${If} $1 != 0
    System::Call 'user32::SetWindowTextW(i r1, t "完成") i .r0'
  ${EndIf}

  nsDialogs::Show
FunctionEnd

Function FinishPageLeave
  ${NSD_GetState} $FinishRunCheckbox $FinishRunCheckboxState
  ${If} $FinishRunCheckboxState == ${BST_CHECKED}
    Call RunMainBinary
  ${EndIf}
FunctionEnd
