;---------------------------------
; GenHub NSIS Installer - Nox App Player style (1:1 clone)
; Borderless full-screen custom window - Chinese UI
;---------------------------------
Unicode true
ManifestDPIAware true

SetCompressor lzma

!include FileFunc.nsh
!include x64.nsh
!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"

; Load Chinese language (replaces MUI_LANGUAGE - works without MUI2 framework)
LoadLanguageFile "${NSISDIR}\Contrib\Language files\SimpChinese.nlf"

; ==================== Defines ====================
!define PRODUCTNAME "GenHub"
!define VERSION "0.1.6"
!define VERSIONWITHBUILD "0.1.6.0"
!define MANUFACTURER "genhub"
!define MAINBINARYNAME "app"
!define MAINBINARYSRCPATH "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\app.exe"
!define DISTDIR "D:\codexhubcn\cc-switch-clone\src-tauri\dist"
!define ICONPATH "D:\codexhubcn\cc-switch-clone\src-tauri\icons\icon.ico"
!define BRANDBG "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\brand-background.bmp"
!define INSTALLBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\install-button.bmp"
!define CANCELBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\cancel-button.bmp"
!define CLOSEBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\close-button.bmp"
!define OUTFILE "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\bundle\nsis\GenHub-Setup-v15.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define DEFAULTINSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
!define ESTIMATEDSIZE "65000"

; ==================== Window style constants ====================
; CRITICAL: GWL_STYLE must be -16 (was missing in previous versions -> gray screen bug)
!ifndef GWL_STYLE
  !define GWL_STYLE -16
!endif
!ifndef GWL_EXSTYLE
  !define GWL_EXSTYLE -20
!endif
!ifndef WS_POPUP
  !define WS_POPUP 0x80000000
!endif
!ifndef WS_VISIBLE
  !define WS_VISIBLE 0x10000000
!endif
!ifndef WS_CLIPSIBLINGS
  !define WS_CLIPSIBLINGS 0x04000000
!endif
!ifndef WS_CLIPCHILDREN
  !define WS_CLIPCHILDREN 0x02000000
!endif
!ifndef SWP_NOZORDER
  !define SWP_NOZORDER 0x0004
!endif
!ifndef SWP_SHOWWINDOW
  !define SWP_SHOWWINDOW 0x0040
!endif
!ifndef SWP_FRAMECHANGED
  !define SWP_FRAMECHANGED 0x0020
!endif
!ifndef SS_CENTER
  !define SS_CENTER 0x00000001
!endif
!ifndef SS_CENTERIMAGE
  !define SS_CENTERIMAGE 0x00000200
!endif
!ifndef SS_NOTIFY
  !define SS_NOTIFY 0x00000100
!endif
!ifndef SW_SHOW
  !define SW_SHOW 1
!endif
!ifndef SW_HIDE
  !define SW_HIDE 0
!endif
!ifndef BM_SETIMAGE
!define BM_SETIMAGE 0x00F7
!endif

!ifndef BS_BITMAP
!define BS_BITMAP 0x0004
!endif

!ifndef SS_NOTIFY
!define SS_NOTIFY 0x0100
!endif

!ifndef LR_LOADFROMFILE
!define LR_LOADFROMFILE 0x0010
!endif
!ifndef IMAGE_BITMAP
  !define IMAGE_BITMAP 0
!endif

; ==================== Variables ====================
Var Dialog
Var BgBitmap
Var BgBitmapHandle
Var BtnBitmap
Var BtnBitmapHandle
Var CancelBtn
Var CancelBtnHandle
Var CloseBtn
Var CloseBtnHandle
Var LicenseCheckbox
Var KeepDataCheckbox
Var KeepData
Var WinStyle
Var DefaultBtn

; ==================== Installer Info ====================
Name "${PRODUCTNAME}"
Icon "${ICONPATH}"
OutFile "${OUTFILE}"
InstallDir "${DEFAULTINSTDIR}"
InstallDirRegKey HKLM "${UNINSTKEY}" "InstallLocation"
RequestExecutionLevel admin
BrandingText " "

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME} 安装程序"
VIAddVersionKey "CompanyName" "${MANUFACTURER}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${MANUFACTURER}"

; ==================== Pages ====================
Page custom NoxWelcomePage NoxWelcomeLeave
Page instfiles InstFilesShow InstFilesLeave

; ==================== Welcome Page ====================
Function NoxWelcomePage
  nsDialogs::Create 1018
  Pop $Dialog

  ${If} $Dialog == error
    MessageBox MB_OK|MB_ICONSTOP "无法创建安装界面，请重试。"
    Abort
  ${EndIf}

  ; --- Make the outer installer window borderless (WS_POPUP, no title bar) ---
  ; Calculate style: WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN
  StrCpy $WinStyle -2147483648        ; WS_POPUP (0x80000000 as signed 32-bit)
  IntOp $WinStyle $WinStyle | 0x10000000  ; WS_VISIBLE
  IntOp $WinStyle $WinStyle | 0x04000000  ; WS_CLIPSIBLINGS
  IntOp $WinStyle $WinStyle | 0x02000000  ; WS_CLIPCHILDREN
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_STYLE}, i $WinStyle) i .r0'
  ; Clear extended style (no WS_EX_WINDOWEDGE etc.)
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_EXSTYLE}, i 0) i .r0'

  ; --- Resize outer window to 680x480 and center on screen ---
  System::Call 'user32::GetSystemMetrics(i 0) i .r0'  ; SM_CXSCREEN
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'  ; SM_CYSCREEN
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2    ; x = (screen_w - 680) / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2    ; y = (screen_h - 480) / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'

  ; --- Resize inner dialog to fill entire window client area ---
  System::Call 'user32::SetWindowPos(i $Dialog, i 0, i 0, i 0, i 680, i 480, i ${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'

  ; --- Hide the default NSIS wizard buttons (Next/Back/Cancel) ---
  ; ID 1=Next/Install, 2=Cancel, 3=Back. Hide and zero-size them.
  GetDlgItem $DefaultBtn $HWNDPARENT 1
  System::Call 'user32::ShowWindow(i $DefaultBtn, i ${SW_HIDE}) i .r0'
  System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -100, i -100, i 0, i 0, i ${SWP_NOZORDER}) i .r0'
  GetDlgItem $DefaultBtn $HWNDPARENT 2
  System::Call 'user32::ShowWindow(i $DefaultBtn, i ${SW_HIDE}) i .r0'
  System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -100, i -100, i 0, i 0, i ${SWP_NOZORDER}) i .r0'
  GetDlgItem $DefaultBtn $HWNDPARENT 3
  System::Call 'user32::ShowWindow(i $DefaultBtn, i ${SW_HIDE}) i .r0'
  System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -100, i -100, i 0, i 0, i ${SWP_NOZORDER}) i .r0'

  ; --- Dark dialog background (matches bottom panel) ---
  ; NOTE: SetCtlColors on the dialog can paint over child controls in custom pages.
  ; We skip it and rely on the background bitmap + explicit control colors.

  ; --- Full-screen background bitmap (680x480) ---
  ; Create at correct size from the start to avoid white rectangle artifact.
  ${NSD_CreateBitmap} 0 0 680 480 ""
  Pop $BgBitmap
  ${NSD_SetImage} $BgBitmap "${BRANDBG}" $BgBitmapHandle
  ; Send to back so controls can render on top. HWND_BOTTOM=1.
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_HIDE}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_SHOW}) i .r0'
  ; Force redraw of the bitmap control to clear any leftover white rectangle
  System::Call 'user32::InvalidateRect(i $BgBitmap, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $BgBitmap) i .r0'

  ; --- Close button (top-right corner, 24x24) ---
  ; STATIC image button: NSD_SetImage (STM_SETIMAGE) works on STATIC controls.
  ; SS_NOTIFY makes the STATIC receive clicks so nsDialogs::OnClick fires.
  ${NSD_CreateBitmap} 644 8 24 24 ""
  Pop $CloseBtn
  ${NSD_SetImage} $CloseBtn "${CLOSEBTN}" $CloseBtnHandle
  System::Call 'user32::GetWindowLongW(i $CloseBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $CloseBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnCloseClick
  nsDialogs::OnClick $CloseBtn $0

  ; --- Install button (STATIC image button with SS_NOTIFY) ---
  ${NSD_CreateBitmap} 170 375 160 48 ""
  Pop $BtnBitmap
  ${NSD_SetImage} $BtnBitmap "${INSTALLBTN}" $BtnBitmapHandle
  System::Call 'user32::GetWindowLongW(i $BtnBitmap, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $BtnBitmap, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnInstallClick
  nsDialogs::OnClick $BtnBitmap $0

  ; --- Cancel button (STATIC image button with SS_NOTIFY) ---
  ${NSD_CreateBitmap} 350 375 160 48 ""
  Pop $CancelBtn
  ${NSD_SetImage} $CancelBtn "${CANCELBTN}" $CancelBtnHandle
  System::Call 'user32::GetWindowLongW(i $CancelBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $CancelBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnCancelClick
  nsDialogs::OnClick $CancelBtn $0

  ; --- Left checkbox: accept user agreement ---
  ${NSD_CreateCheckbox} 0 0 10 10 "接受《用户服务协议》"
  Pop $LicenseCheckbox
  CreateFont $0 "Microsoft YaHei" 10 400
  SendMessage $LicenseCheckbox ${WM_SETFONT} $0 0
  SetCtlColors $LicenseCheckbox 0xcccccc 0x0e0c26
  System::Call 'user32::SetWindowPos(i $LicenseCheckbox, i 0, i 20, i 435, i 240, i 20, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $LicenseCheckbox, i ${SW_SHOW}) i .r0'
  ${NSD_Check} $LicenseCheckbox

  ; --- Right checkbox: keep data ---
  ${NSD_CreateCheckbox} 0 0 10 10 "保留数据安装"
  Pop $KeepDataCheckbox
  SendMessage $KeepDataCheckbox ${WM_SETFONT} $0 0
  SetCtlColors $KeepDataCheckbox 0xcccccc 0x0e0c26
  System::Call 'user32::SetWindowPos(i $KeepDataCheckbox, i 0, i 420, i 435, i 240, i 20, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $KeepDataCheckbox, i ${SW_SHOW}) i .r0'
  ${NSD_Check} $KeepDataCheckbox

  ; Force repaint of the entire window so controls become visible
  System::Call 'user32::UpdateWindow(i $HWNDPARENT) i .r0'

  nsDialogs::Show
FunctionEnd

Function OnCloseClick
  SendMessage $HWNDPARENT 0x0010 0 0  ; WM_CLOSE
FunctionEnd

Function OnInstallClick
  ; Check license agreement
  ${NSD_GetState} $LicenseCheckbox $0
  ${If} $0 != ${BST_CHECKED}
    MessageBox MB_OK|MB_ICONEXCLAMATION "请先接受《用户服务协议》后再继续安装。"
    Return
  ${EndIf}

  ; Save keep-data state
  ${NSD_GetState} $KeepDataCheckbox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $KeepData 1
  ${Else}
    StrCpy $KeepData 0
  ${EndIf}

  ; Proceed to next page (instfiles)
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd

Function OnCancelClick
  MessageBox MB_YESNO|MB_ICONQUESTION "确定要取消安装吗？" IDNO cancelAbort
    Quit
  cancelAbort:
    ; user chose No, do nothing - stay on page
FunctionEnd

Function NoxWelcomeLeave
  ${If} $KeepData == ""
    StrCpy $KeepData 1
  ${EndIf}
FunctionEnd

; ==================== InstFiles Page ====================
Function InstFilesShow
  ; Make this window borderless to match the welcome page style
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_STYLE}, i $WinStyle) i .r0'
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_EXSTYLE}, i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'
FunctionEnd

Function InstFilesLeave
FunctionEnd

; ==================== Check Running App ====================
Function CheckRunningApp
  FindWindow $0 "" "${PRODUCTNAME}"
  ${If} $0 != 0
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "${PRODUCTNAME} 正在运行，请先关闭后再继续安装。" IDOK killApp IDCANCEL cancelInstall
    killApp:
      SendMessage $0 ${WM_CLOSE} 0 0
      Sleep 1000
      FindWindow $0 "" "${PRODUCTNAME}"
      ${If} $0 != 0
        MessageBox MB_OK|MB_ICONSTOP "无法关闭 ${PRODUCTNAME}，请手动关闭后重试。"
        Abort
      ${EndIf}
      Goto proceedInstall
    cancelInstall:
      Abort
    proceedInstall:
  ${EndIf}
FunctionEnd

; ==================== Install Section ====================
Section "安装" SecInstall
  Call CheckRunningApp

  ; If keep-data is off, clean previous installation
  ${If} $KeepData == 0
    ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      RMDir /r "$INSTDIR\assets"
      Delete "$INSTDIR\index.html"
    ${EndIf}
  ${EndIf}

  SetOutPath "$INSTDIR"
  DetailPrint "正在解压文件..."
  File "${MAINBINARYSRCPATH}"
  File /r "${DISTDIR}\*.*"

  DetailPrint "正在创建快捷方式..."
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKLM "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${MAINBINARYNAME}.exe"
  WriteRegStr HKLM "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr HKLM "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTKEY}" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoRepair" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "EstimatedSize" ${ESTIMATEDSIZE}

  CreateShortCut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
  CreateDirectory "$SMPROGRAMS\${PRODUCTNAME}"
  CreateShortCut "$SMPROGRAMS\${PRODUCTNAME}\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
  CreateShortCut "$SMPROGRAMS\${PRODUCTNAME}\卸载 ${PRODUCTNAME}.lnk" "$INSTDIR\uninstall.exe"

  DetailPrint "安装完成！"
SectionEnd

; ==================== Uninstaller ====================
Function un.OnUninstSuccess
  MessageBox MB_OK|MB_ICONINFORMATION "${PRODUCTNAME} 已成功卸载。"
FunctionEnd

Section "Uninstall"
  FindWindow $0 "" "${PRODUCTNAME}"
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONSTOP "请先关闭 ${PRODUCTNAME} 后再卸载。"
    Abort
  ${EndIf}

  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  RMDir /r "$INSTDIR\assets"
  Delete "$INSTDIR\index.html"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\${PRODUCTNAME}.lnk"
  RMDir /r "$SMPROGRAMS\${PRODUCTNAME}"
  DeleteRegKey HKLM "${UNINSTKEY}"

  MessageBox MB_YESNO|MB_ICONQUESTION "是否同时删除用户数据和配置文件？" IDNO skipUserData
    RMDir /r "$APPDATA\${MANUFACTURER}\${PRODUCTNAME}"
    RMDir /r "$LOCALAPPDATA\${MANUFACTURER}\${PRODUCTNAME}"
    RMDir "$APPDATA\${MANUFACTURER}"
    RMDir "$LOCALAPPDATA\${MANUFACTURER}"
  skipUserData:
  Call un.OnUninstSuccess
SectionEnd
