; GenHub 安装程序 - B 方案（深色单栏）
; 流程：许可协议页 -> 欢迎页 -> 确认页 -> 安装页
; 无边框全屏自定义窗口 - 中文界面
Unicode true
ManifestDPIAware true

SetCompressor lzma

!include FileFunc.nsh
!include x64.nsh
; 让 MUI 在窗口初始化时调用我们自定义的 GuiInit，而不是自动生成 .onGUIInit
!define MUI_CUSTOMFUNCTION_GUIINIT GuiInit
!include "MUI.nsh"
!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"
!include "InstallOptions.nsh"

!define PRODUCTNAME "GenHub"
!define VERSION "0.1.8"
!define VERSIONWITHBUILD "0.1.8.0"
!define MANUFACTURER "genhub"
!define MAINBINARYNAME "app"
!define MAINBINARYSRCPATH "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\app.exe"
!define LIBSRCPATH "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\app_lib.dll"
!define ICONSRCPATH "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\resources\icon.ico"
!define ICONPATH "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\installer-icon.ico"
!define BRANDBG "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\brand-background.bmp"
!define LICENSE_BG "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\license-background.bmp"
!define CONFIRM_BG "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\confirm-background.bmp"
!define INSTALLBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\install-button.bmp"
!define NEXTBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\next-button.bmp"
!define CANCELBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\cancel-button.bmp"
!define BACKBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\back-button.bmp"
!define AGREE_EN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\agree-enabled.bmp"
!define AGREE_DIS "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\agree-disabled.bmp"
!define CHECKBOX_UNCHECKED "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\checkbox-unchecked.bmp"
!define CHECKBOX_CHECKED "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\checkbox-checked.bmp"
!define LICENSE_TXT "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\license.txt"
!define WEBVIEW2INST "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\MicrosoftEdgeWebView2RuntimeInstallerX64.exe"
!define WEBVIEW2_GUID "{F3017226-FE2A-4295-8BDF-968B7CB1B2EA}"
!define UNINSTBG "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\uninstall-background.bmp"
!define PROGRESSBG "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\progress-background.bmp"
!define UNINSTALLBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\uninstall-button.bmp"
!define FINISHB "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\finish-button.bmp"
!define CLOSEBTN "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\close-button.bmp"
!define BRANDLOGO "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\brand-logo.bmp"
!define OUTFILE "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\dist\GenHub_0.1.8_x64-setup.exe"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define DEFAULTINSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"

; ===== 统一深色主题令牌（全页共用，改色只改这一处）=====
!define THEME_APP_BG      0x0A0C12   ; 最深层 / 页面底
!define THEME_SURFACE     0x12161E   ; 面板 / 标签底
!define THEME_INPUT       0x161A22   ; 输入框 / 编辑区底
!define THEME_ELEVATED    0x232A36   ; 次操作按钮底（取消/返回）
!define THEME_TEXT        0xE0E6F0   ; 主文字（浅蓝灰）
!define THEME_TEXT_DIM    0x8A94A6   ; 次级灰字
!define THEME_TEXT_WHITE  0xFFFFFF   ; 强调白字
!define THEME_ACCENT      0x3D7FD7   ; 主操作蓝（位图按钮 next/install/finish 同款，仅作文档）
!define THEME_DANGER      0xB83C3C   ; 危险红（卸载按钮同款，仅作文档）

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
!ifndef WS_CHILD
  !define WS_CHILD 0x40000000
!endif
!ifndef WS_BORDER
  !define WS_BORDER 0x00800000
!endif
!ifndef WS_CLIPSIBLINGS
  !define WS_CLIPSIBLINGS 0x04000000
!endif
!ifndef WS_CLIPCHILDREN
  !define WS_CLIPCHILDREN 0x02000000
!endif
!ifndef WS_TABSTOP
  !define WS_TABSTOP 0x00010000
!endif
!ifndef WS_VSCROLL
  !define WS_VSCROLL 0x00200000
!endif
!ifndef ES_MULTILINE
  !define ES_MULTILINE 0x0004
!endif
!ifndef ES_READONLY
  !define ES_READONLY 0x0800
!endif
!ifndef ES_AUTOVSCROLL
  !define ES_AUTOVSCROLL 0x0040
!endif
!ifndef SWP_NOSIZE
  !define SWP_NOSIZE 0x0001
!endif
!ifndef SWP_NOMOVE
  !define SWP_NOMOVE 0x0002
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
!ifndef LR_LOADFROMFILE
  !define LR_LOADFROMFILE 0x0010
!endif
!ifndef IMAGE_BITMAP
  !define IMAGE_BITMAP 0
!endif
!ifndef WM_SETTEXT
  !define WM_SETTEXT 0x000C
!endif
!ifndef WM_SETREDRAW
  !define WM_SETREDRAW 0x000B
!endif
!ifndef WM_SETFONT
  !define WM_SETFONT 0x0030
!endif
!ifndef WM_NEXTDLGCTL
  !define WM_NEXTDLGCTL 0x0028
!endif
!ifndef EM_LIMITTEXT
  !define EM_LIMITTEXT 0x00C5
!endif
!ifndef BM_CLICK
  !define BM_CLICK 0x00F5
!endif
!ifndef PBM_SETRANGE32
  !define PBM_SETRANGE32 0x0406
!endif
!ifndef PBM_SETPOS
  !define PBM_SETPOS 0x0402
!endif
!ifndef ES_WANTRETURN
  !define ES_WANTRETURN 0x1000
!endif
!ifndef WS_EX_STATICEDGE
  !define WS_EX_STATICEDGE 0x00020000
!endif
!ifndef WS_EX_CLIENTEDGE
  !define WS_EX_CLIENTEDGE 0x00000200
!endif
!ifndef EM_SETSEL
  !define EM_SETSEL 0x0B1
!endif
!ifndef EM_REPLACESEL
  !define EM_REPLACESEL 0x0C2
!endif
!ifndef EM_SCROLLCARET
  !define EM_SCROLLCARET 0x0B7
!endif
!ifndef EM_HIDESELECTION
  !define EM_HIDESELECTION 0x00B9
!endif
!ifndef WM_VSCROLL
  !define WM_VSCROLL 0x0115
!endif
!ifndef WM_NCLBUTTONDOWN
  !define WM_NCLBUTTONDOWN 0x00A1
!endif
!ifndef HTCAPTION
  !define HTCAPTION 2
!endif
!ifndef SB_TOP
  !define SB_TOP 6
!endif
!ifndef EM_SETREADONLY
  !define EM_SETREADONLY 0x0CF
!endif
!ifndef EM_SETBKGNDCOLOR
  !define EM_SETBKGNDCOLOR 0x44B
!endif
!ifndef EM_SETCHARFORMAT
  !define EM_SETCHARFORMAT 0x44C
!endif
!ifndef CFM_COLOR
  !define CFM_COLOR 0x40000000
!endif
!ifndef SCF_ALL
  !define SCF_ALL 0x0004
!endif
!ifndef PBS_SMOOTH
  !define PBS_SMOOTH 0x0001
!endif
!ifndef PBM_SETBARCOLOR
  !define PBM_SETBARCOLOR 0x0409
!endif
!ifndef PBM_SETBKCOLOR
  !define PBM_SETBKCOLOR 0x040A
!endif
!ifndef WS_CHILD
  !define WS_CHILD 0x40000000
!endif
!ifndef WS_VISIBLE
  !define WS_VISIBLE 0x10000000
!endif
!ifndef SS_BITMAP
  !define SS_BITMAP 0x000E
!endif
!ifndef SWP_HIDEWINDOW
  !define SWP_HIDEWINDOW 0x0080
!endif
!ifndef SWP_NOACTIVATE
  !define SWP_NOACTIVATE 0x2000
!endif
!ifndef RDW_INVALIDATE
  !define RDW_INVALIDATE 0x0001
!endif
!ifndef RDW_ERASE
  !define RDW_ERASE 0x0004
!endif
!ifndef RDW_FRAME
  !define RDW_FRAME 0x0400
!endif
!ifndef RDW_UPDATENOW
  !define RDW_UPDATENOW 0x0100
!endif

Var Dialog
Var BgBitmap
Var BgBitmapHandle
Var LogoBitmap
Var LogoHandle
Var InstallBtn
Var InstallBtnHandle
Var CancelBtn
Var CancelBtnHandle
Var CloseBtn
Var CloseBtnHandle
Var PathEdit
Var BrowseBtn
Var WinStyle
Var DefaultBtn
Var LicenseEdit
Var AgreeChk
Var AgreeChkHandle
Var AgreeChkLabel
Var AgreeBtn
Var AgreeBtnHandle
Var AgreeChecked
Var ConfirmPathLabel
Var ConfirmSizeLabel
Var WebView2Installed
Var UnDialog
Var UnBgBitmap
Var UnBgBitmapHandle
Var UnCancelBtn
Var UnCancelBtnHandle
Var UnUninstallBtn
Var UnUninstallBtnHandle
Var UnFinishBtn
Var UnFinishBtnHandle
Var UnProgress
Var UnStatusLabel
Var UnChk
Var UnDeleteUser
Var UnAppPID
Var InstFilesBg

; 统一去边框/去标题栏 + 重绘框架
Function SetBorderless
  ; 强制主窗口为无边框 POPUP，去掉标题栏/边框/系统菜单/最大化最小化框
  StrCpy $WinStyle ${WS_POPUP}
  IntOp $WinStyle $WinStyle | ${WS_VISIBLE}
  IntOp $WinStyle $WinStyle | ${WS_CLIPSIBLINGS}
  IntOp $WinStyle $WinStyle | ${WS_CLIPCHILDREN}
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_STYLE}, i $WinStyle) i .r0'
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_EXSTYLE}, i 0) i .r0'

  ; 用实际目标尺寸 680x480 强制重算非客户区并立即重绘框架，否则标题栏残留白边
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i 0, i 0, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOMOVE}|${SWP_NOZORDER}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::RedrawWindow(i $HWNDPARENT, i 0, i 0, i ${RDW_INVALIDATE}|${RDW_ERASE}|${RDW_FRAME}|${RDW_UPDATENOW}) i .r0'

  ; 如果 nsDialogs 子对话框已创建，也去掉它的边框/凹陷/静态边，避免顶部标题栏残留
  ${If} $Dialog != 0
    System::Call 'user32::GetWindowLongW(i $Dialog, i ${GWL_STYLE}) i .r0'
    IntOp $0 $0 & ~0x00CF0000  ; 清除 WS_CAPTION|WS_BORDER|WS_THICKFRAME|WS_SYSMENU|WS_MINIMIZEBOX|WS_MAXIMIZEBOX
    IntOp $0 $0 | ${WS_CHILD}
    IntOp $0 $0 | ${WS_VISIBLE}
    IntOp $0 $0 | ${WS_CLIPSIBLINGS}
    System::Call 'user32::SetWindowLongW(i $Dialog, i ${GWL_STYLE}, i $0) i .r0'
    System::Call 'user32::GetWindowLongW(i $Dialog, i ${GWL_EXSTYLE}) i .r0'
    IntOp $0 $0 & ~0x00000200  ; 清除 WS_EX_CLIENTEDGE
    IntOp $0 $0 & ~0x00020000  ; 清除 WS_EX_STATICEDGE
    IntOp $0 $0 & ~0x00000100  ; 清除 WS_EX_WINDOWEDGE
    System::Call 'user32::SetWindowLongW(i $Dialog, i ${GWL_EXSTYLE}, i $0) i .r0'
    System::Call 'user32::SetWindowPos(i $Dialog, i 0, i 0, i 0, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOZORDER}|${SWP_NOACTIVATE}) i .r0'
  ${EndIf}
FunctionEnd

; 隐藏 NSIS Modern UI 2 页头控件（标题 1037 / 副标题 1038 / 页头图片 1046）
; 自定义 Page 仍会创建这些控件，导致顶部出现旧图标/白条；必须显式隐藏。
Function HideMUIHeader
  GetDlgItem $0 $HWNDPARENT 1037
  ${If} $0 != 0
    System::Call 'user32::ShowWindow(i $0, i ${SW_HIDE}) i .r0'
    System::Call 'user32::SetWindowPos(i $0, i 0, i -32000, i -32000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1038
  ${If} $0 != 0
    System::Call 'user32::ShowWindow(i $0, i ${SW_HIDE}) i .r0'
    System::Call 'user32::SetWindowPos(i $0, i 0, i -32000, i -32000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1046
  ${If} $0 != 0
    System::Call 'user32::ShowWindow(i $0, i ${SW_HIDE}) i .r0'
    System::Call 'user32::SetWindowPos(i $0, i 0, i -32000, i -32000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
FunctionEnd

; 隐藏 NSIS 默认的 下一步/取消/上一步 按钮
; 每页在 nsDialogs::Show 前再调一次，避免这些按钮闪出来或透出来
Function HideDefaultButtons
  ; 1=下一步 2=取消 3=上一步：彻底移出可视区并隐藏，防止透出白块。
  ; 注意：绝不能 EnableWindow 0 禁用——OnAgreeClick/OnCancelClick 是靠
  ; 给这些默认按钮 SendMessage BM_CLICK 来翻页/关闭的，一旦禁用 BM_CLICK 就石沉大海，
  ; 表现为"同意并继续/取消/X 全部失效"。所以只隐藏+移出屏幕，保留 enabled。
  GetDlgItem $DefaultBtn $HWNDPARENT 1
  ${If} $DefaultBtn != 0
    System::Call 'user32::ShowWindow(i $DefaultBtn, i ${SW_HIDE}) i .r0'
    System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -32000, i -32000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  GetDlgItem $DefaultBtn $HWNDPARENT 2
  ${If} $DefaultBtn != 0
    System::Call 'user32::ShowWindow(i $DefaultBtn, i ${SW_HIDE}) i .r0'
    System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -32000, i -32000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  GetDlgItem $DefaultBtn $HWNDPARENT 3
  ${If} $DefaultBtn != 0
    System::Call 'user32::ShowWindow(i $DefaultBtn, i ${SW_HIDE}) i .r0'
    System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -32000, i -32000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
FunctionEnd

; 窗口初始化完成、首个页面显示前就去边框+藏默认按钮+MUI 页头，避免页面创建瞬间标题栏/默认按钮/页头闪出来
Function GuiInit
  Call SetBorderless
  Call HideDefaultButtons
  Call HideMUIHeader
FunctionEnd

; 无边框窗口拖动：在背景空白处按下鼠标时，模拟"标题栏"拖动（WM_NCLBUTTONDOWN HTCAPTION）
Function OnDragMove
  SendMessage $HWNDPARENT ${WM_NCLBUTTONDOWN} ${HTCAPTION} 0
FunctionEnd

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

; 许可协议页：自定义深色页（与确认页 BConfirmPage 同结构：背景图垫底 + 后续控件在其上，不加任何额外 SetWindowPos/置顶 hack）
; 自检工具（Python 控件树枚举 + WindowFromPoint 命中检测）已确认：按钮 hit_self 全 true、EDIT 文本装载成功、滚动条样式就绪。
Page custom BLicensePage
Page custom BSchemeWelcomePage BSchemeWelcomeLeave
Page custom BConfirmPage BConfirmLeave
Page instfiles InstFilesPre InstFilesShow InstFilesLeave

; 全局：安装进度页永远不显示 details 区域，避免默认大白板
ShowInstDetails nevershow

!insertmacro MUI_LANGUAGE "SimpChinese"

UninstPage custom un.ConfirmPage
UninstPage custom un.ProgressPage

; ---------------- 许可协议页（自定义深色，与确认页 BConfirmPage 同结构） ----------------
Function BLicensePage
  nsDialogs::Create 1018
  Pop $Dialog
  ${If} $Dialog == error
    MessageBox MB_OK|MB_ICONSTOP "无法创建安装界面，请重试。"
    Abort
  ${EndIf}

  Call SetBorderless

  System::Call 'user32::GetSystemMetrics(i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::SetWindowPos(i $Dialog, i 0, i 0, i 0, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'

  ; 显式设置窗口/任务栏图标（NSIS Icon 指令仅设置 exe 图标资源；自定义页窗口图标可能仍用默认，需手动加载）
  System::Call 'user32::LoadImageW(i 0, w "${ICONPATH}", i 1, i 0, i 0, i 0x0010) i .r1'
  ${If} $1 != 0
    System::Call 'user32::SendMessageW(i $HWNDPARENT, i 0x0080, i 1, i r1) i .r0' ; WM_SETICON ICON_BIG
    System::Call 'user32::SendMessageW(i $HWNDPARENT, i 0x0080, i 0, i r1) i .r0' ; WM_SETICON ICON_SMALL
  ${EndIf}

  ; 背景图：与确认页完全相同的垫底+重绘流程（验证可用，按钮未被盖）
  ${NSD_CreateBitmap} 0 0 680 480 ""
  Pop $BgBitmap
  ${NSD_SetImage} $BgBitmap "${LICENSE_BG}" $BgBitmapHandle
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_HIDE}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_SHOW}) i .r0'
  System::Call 'user32::InvalidateRect(i $BgBitmap, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $BgBitmap) i .r0'
  ; 背景图支持拖动：点击背景空白处即拖动整个无边框窗口
  System::Call 'user32::GetWindowLongW(i $BgBitmap, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $BgBitmap, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnDragMove
  nsDialogs::OnClick $BgBitmap $0

  ; 协议文本框：标准 EDIT 多行，深色背景（SetCtlColors 已验证深色背景生效），【不】加 ES_AUTOVSCROLL（避免与手动拖动冲突→滚动条乱跳）
  ; 加 ES_READONLY 创建时只读，并去掉 WS_TABSTOP 防止按 Tab 获得焦点
  nsDialogs::CreateControl /NOUNLOAD "EDIT" \
    "${WS_CHILD}|${WS_VISIBLE}|${WS_BORDER}|${WS_VSCROLL}|${ES_MULTILINE}|${ES_WANTRETURN}|${ES_READONLY}" \
    "${WS_EX_STATICEDGE}" 32 144 616 244 ""
  Pop $LicenseEdit
  CreateFont $0 "Microsoft YaHei" 10 400
  SendMessage $LicenseEdit ${WM_SETFONT} $0 0
  SetCtlColors $LicenseEdit ${THEME_TEXT} ${THEME_INPUT}
  Call LoadLicenseText
  SendMessage $LicenseEdit ${EM_SETREADONLY} 1 0
  ; 隐藏选中高亮：协议文本只读但仍可被鼠标点击选中，EM_HIDESELECTION 让选中区域不显示高亮，
  ; 避免用户点击界面时条款文字被意外选中、影响阅读体验
  SendMessage $LicenseEdit ${EM_HIDESELECTION} 1 0

  ; 同意勾选框：改用自定义位图复选框，标准 Checkbox 的方框被系统主题画成深色、在深色底上看不清。
  StrCpy $AgreeChecked 0
  ${NSD_CreateBitmap} 50 408 22 22 ""
  Pop $AgreeChk
  ${NSD_SetImage} $AgreeChk "${CHECKBOX_UNCHECKED}" $AgreeChkHandle
  System::Call 'user32::GetWindowLongW(i $AgreeChk, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $AgreeChk, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnAgreeCheck
  nsDialogs::OnClick $AgreeChk $0

  ${NSD_CreateLabel} 78 408 390 22 "我已阅读并同意上述许可条款"
  Pop $AgreeChkLabel
  SendMessage $AgreeChkLabel ${WM_SETFONT} $0 0
  SetCtlColors $AgreeChkLabel ${THEME_TEXT_WHITE} ${THEME_APP_BG}
  GetFunctionAddress $0 OnAgreeCheck
  nsDialogs::OnClick $AgreeChkLabel $0

  ; 取消按钮（位图，与确认页同款）
  ${NSD_CreateBitmap} 510 400 140 40 ""
  Pop $CancelBtn
  ${NSD_SetImage} $CancelBtn "${CANCELBTN}" $CancelBtnHandle
  System::Call 'user32::GetWindowLongW(i $CancelBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $CancelBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnCancelClick
  nsDialogs::OnClick $CancelBtn $0

  ; 右上角关闭按钮（×）—— 用位图按钮，避免系统 Button 主题覆盖文字色
  ${NSD_CreateBitmap} 640 8 32 32 ""
  Pop $CloseBtn
  ${NSD_SetImage} $CloseBtn "${CLOSEBTN}" $CloseBtnHandle
  System::Call 'user32::GetWindowLongW(i $CloseBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $CloseBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnCancelClick
  nsDialogs::OnClick $CloseBtn $0

  ; 同意按钮（位图，勾选前禁用）
  ${NSD_CreateBitmap} 350 400 140 40 ""
  Pop $AgreeBtn
  ${NSD_SetImage} $AgreeBtn "${AGREE_DIS}" $AgreeBtnHandle
  System::Call 'user32::GetWindowLongW(i $AgreeBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $AgreeBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnAgreeClick
  nsDialogs::OnClick $AgreeBtn $0
  EnableWindow $AgreeBtn 0
  GetFunctionAddress $0 OnAgreeCheck
  nsDialogs::OnClick $AgreeChk $0

  ; 强制 z-order：背景图沉底，所有交互控件依次置顶（防止全屏背景图盖住按钮/EDIT/勾选框——这是"按钮消失"的真凶）
  ; flags = SWP_NOSIZE(0x0001)|SWP_NOMOVE(0x0002)：只改 z-order，不动位置/尺寸
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'
  System::Call 'user32::SetWindowPos(i $LicenseEdit, i 0, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'
  System::Call 'user32::SetWindowPos(i $AgreeChk, i 0, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'
  System::Call 'user32::SetWindowPos(i $AgreeChkLabel, i 0, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'
  System::Call 'user32::SetWindowPos(i $CancelBtn, i 0, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'
  System::Call 'user32::SetWindowPos(i $CloseBtn, i 0, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'
  System::Call 'user32::SetWindowPos(i $AgreeBtn, i 0, i 0, i 0, i 0, i 0, i 0x0001|0x0002) i .r0'

  Call HideMUIHeader
  Call HideDefaultButtons
  nsDialogs::Show
FunctionEnd

Function LoadLicenseText
  InitPluginsDir
  File "/oname=$PLUGINSDIR\license.txt" "${LICENSE_TXT}"
  ; 加载期间锁住 EDIT 重绘，避免用户看到逐行追加导致的上下抖动
  SendMessage $LicenseEdit ${WM_SETREDRAW} 0 0
  FileOpen $0 "$PLUGINSDIR\license.txt" r
  SendMessage $LicenseEdit ${WM_SETTEXT} 0 "STR:"
  licenseReadLoop:
    FileRead $0 $3
    IfErrors licenseReadDone
    StrCpy $4 "$3$\r$\n"
    SendMessage $LicenseEdit ${EM_SETSEL} -1 -1
    SendMessage $LicenseEdit ${EM_REPLACESEL} 0 "STR:$4"
    Goto licenseReadLoop
  licenseReadDone:
  FileClose $0
  ; 加载后强制滚动条归位到顶部（逐行 EM_REPLACESEL 追加会让视图停在末尾，需显式滚回顶部）
  SendMessage $LicenseEdit ${EM_SETSEL} 0 0
  SendMessage $LicenseEdit ${WM_VSCROLL} ${SB_TOP} 0
  SendMessage $LicenseEdit ${EM_SCROLLCARET} 0 0
  ; 隐藏选中高亮：即使之前有选中也不显示
  SendMessage $LicenseEdit ${EM_HIDESELECTION} 1 0
  SendMessage $LicenseEdit ${WM_SETREDRAW} 1 0
  System::Call 'user32::InvalidateRect(i $LicenseEdit, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $LicenseEdit) i .r0'
  ; 把焦点从协议 EDIT 移走，避免它一显示就带焦点/插入符/选中
  System::Call 'user32::SetFocus(i $HWNDPARENT) i .r0'
  ; 禁用协议文本框：只读后用户点击仍会选中高亮，彻底禁用可消除选中；
  ; 多行编辑框禁用后滚动条与滚轮仍保留，不影响阅读长协议。
  EnableWindow $LicenseEdit 0
FunctionEnd

Function OnAgreeCheck
  ${If} $AgreeChecked == 1
    StrCpy $AgreeChecked 0
    ${NSD_SetImage} $AgreeChk "${CHECKBOX_UNCHECKED}" $AgreeChkHandle
    ${NSD_SetImage} $AgreeBtn "${AGREE_DIS}" $AgreeBtnHandle
    EnableWindow $AgreeBtn 0
  ${Else}
    StrCpy $AgreeChecked 1
    ${NSD_SetImage} $AgreeChk "${CHECKBOX_CHECKED}" $AgreeChkHandle
    ${NSD_SetImage} $AgreeBtn "${AGREE_EN}" $AgreeBtnHandle
    EnableWindow $AgreeBtn 1
  ${EndIf}
FunctionEnd

Function OnAgreeClick
  ${If} $AgreeChecked != 1
    Return
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd


; ---------------- 欢迎页 ----------------
Function BSchemeWelcomePage
  nsDialogs::Create 1018
  Pop $Dialog

  ${If} $Dialog == error
    MessageBox MB_OK|MB_ICONSTOP "无法创建安装界面，请重试。"
    Abort
  ${EndIf}

  Call SetBorderless

  System::Call 'user32::GetSystemMetrics(i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'

  System::Call 'user32::SetWindowPos(i $Dialog, i 0, i 0, i 0, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'

  ${NSD_CreateBitmap} 0 0 680 480 ""
  Pop $BgBitmap
  ${NSD_SetImage} $BgBitmap "${BRANDBG}" $BgBitmapHandle
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_HIDE}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_SHOW}) i .r0'
  System::Call 'user32::InvalidateRect(i $BgBitmap, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $BgBitmap) i .r0'
  ; 背景图支持拖动：点击背景空白处即拖动整个无边框窗口
  System::Call 'user32::GetWindowLongW(i $BgBitmap, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $BgBitmap, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnDragMove
  nsDialogs::OnClick $BgBitmap $0

  ; 品牌 logo（青绿圆环+黄橙弧），顶部居中
  ${NSD_CreateBitmap} 230 40 220 60 ""
  Pop $LogoBitmap
  ${NSD_SetImage} $LogoBitmap "${BRANDLOGO}" $LogoHandle

  ${NSD_CreateText} 60 264 460 32 "$INSTDIR"
  Pop $PathEdit
  ; 去掉 EDIT 默认的白边框/凹陷边框，避免路径框周围出现小白块
  System::Call 'user32::GetWindowLongW(i $PathEdit, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 & ~${WS_BORDER}
  System::Call 'user32::SetWindowLongW(i $PathEdit, i ${GWL_STYLE}, i $0) i .r0'
  System::Call 'user32::GetWindowLongW(i $PathEdit, i ${GWL_EXSTYLE}) i .r0'
  IntOp $0 $0 & ~${WS_EX_CLIENTEDGE}
  IntOp $0 $0 & ~${WS_EX_STATICEDGE}
  System::Call 'user32::SetWindowLongW(i $PathEdit, i ${GWL_EXSTYLE}, i $0) i .r0'
  System::Call 'user32::SetWindowPos(i $PathEdit, i 0, i 0, i 0, i 0, i 0, i ${SWP_FRAMECHANGED}|${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOZORDER}|${SWP_NOACTIVATE}) i .r0'
  CreateFont $0 "Microsoft YaHei" 10 400
  SendMessage $PathEdit ${WM_SETFONT} $0 0
  SetCtlColors $PathEdit ${THEME_TEXT} ${THEME_INPUT}

  ${NSD_CreateButton} 540 260 85 40 "浏览"
  Pop $BrowseBtn
  SendMessage $BrowseBtn ${WM_SETFONT} $0 0
  SetCtlColors $BrowseBtn ${THEME_TEXT_WHITE} ${THEME_ELEVATED}
  GetFunctionAddress $0 OnBrowseClick
  nsDialogs::OnClick $BrowseBtn $0

  ${NSD_CreateBitmap} 510 400 140 40 ""
  Pop $InstallBtn
  ${NSD_SetImage} $InstallBtn "${NEXTBTN}" $InstallBtnHandle
  System::Call 'user32::GetWindowLongW(i $InstallBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $InstallBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnNextClick
  nsDialogs::OnClick $InstallBtn $0

  ${NSD_CreateBitmap} 350 400 140 40 ""
  Pop $CancelBtn
  ${NSD_SetImage} $CancelBtn "${CANCELBTN}" $CancelBtnHandle
  System::Call 'user32::GetWindowLongW(i $CancelBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $CancelBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnCancelClick
  nsDialogs::OnClick $CancelBtn $0

  System::Call 'user32::UpdateWindow(i $HWNDPARENT) i .r0'

  ; 修复层级：背景位图沉到最底层，交互控件全部置顶，避免背景图遮挡按钮导致点击落空
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $LogoBitmap, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $PathEdit, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $BrowseBtn, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $InstallBtn, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $CancelBtn, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'

  Call HideMUIHeader
  Call HideDefaultButtons
  nsDialogs::Show
FunctionEnd

Function OnBrowseClick
  ; SHBrowseForFolder 需要 COM 初始化，否则在此回调里可能直接返回 NULL 而不弹窗
  System::Call 'ole32::CoInitialize(i 0) i .r9'
  !ifndef BIF_RETURNONLYFSDIRS
    !define BIF_RETURNONLYFSDIRS 0x00000001
  !endif
  !ifndef BIF_NEWDIALOGSTYLE
    !define BIF_NEWDIALOGSTYLE 0x00000040
  !endif
  ; BROWSEINFO: hwndOwner, pidlRoot, pszDisplayName, lpszTitle, ulFlags, lpfn, lParam, iImage
  ; 单独分配标题宽字符串，再取指针放入 BROWSEINFO（结构字面量内嵌 &w 不可靠）
  System::Call '*(&w1024 "选择 GenHub 的安装位置") i .r6'
  ; BROWSEINFO: hwndOwner, pidlRoot, pszDisplayName, lpszTitle, ulFlags(65=RETURNONLYFSDIRS|NEWDIALOGSTYLE), lpfn, lParam, iImage
  System::Call '*(&i4 $HWNDPARENT, &i4 0, &i4 0, i r6, &i4 65, &i4 0, &i4 0, &i4 0) i .r1'
  System::Call 'shell32::SHBrowseForFolderW(i r1) i .r2'
  ${If} $2 != 0
    System::Call '*(&w${NSIS_MAX_STRLEN}) i .r3'
    System::Call 'shell32::SHGetPathFromIDListW(i r2, i r3) i .r4'
    ${If} $4 != 0
      System::Call '*$3(&t${NSIS_MAX_STRLEN} .r5)'
      StrCpy $INSTDIR $5
      SendMessage $PathEdit ${WM_SETTEXT} 0 "STR:$INSTDIR"
    ${EndIf}
    System::Free $3
    System::Call 'ole32::CoTaskMemFree(i r2)'
  ${EndIf}
  System::Free $1
  System::Free $6
  System::Call 'ole32::CoUninitialize()'
FunctionEnd

Function OnNextClick
  ; 直接 GetWindowTextW 读路径框；nsDialogs 宏在此回调里不可靠。
  ; 读空时保留原 $INSTDIR，避免把用户通过"浏览"选好的目录覆盖掉。
  System::Call 'user32::GetWindowTextW(i $PathEdit, t .r0, i ${NSIS_MAX_STRLEN}) i .r1'
  Pop $0
  ${If} $0 != ""
    StrCpy $INSTDIR $0
  ${EndIf}
  ${If} $INSTDIR == ""
    MessageBox MB_OK|MB_ICONEXCLAMATION "请选择安装位置。"
    Return
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd

; ---------------- 确认页 ----------------
Function BConfirmPage
  nsDialogs::Create 1018
  Pop $Dialog

  ${If} $Dialog == error
    MessageBox MB_OK|MB_ICONSTOP "无法创建安装界面，请重试。"
    Abort
  ${EndIf}

  Call SetBorderless

  System::Call 'user32::GetSystemMetrics(i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::SetWindowPos(i $Dialog, i 0, i 0, i 0, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'

  ${NSD_CreateBitmap} 0 0 680 480 ""
  Pop $BgBitmap
  ${NSD_SetImage} $BgBitmap "${CONFIRM_BG}" $BgBitmapHandle
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_HIDE}) i .r0'
  System::Call 'user32::ShowWindow(i $BgBitmap, i ${SW_SHOW}) i .r0'
  System::Call 'user32::InvalidateRect(i $BgBitmap, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $BgBitmap) i .r0'
  ; 背景图支持拖动：点击背景空白处即拖动整个无边框窗口
  System::Call 'user32::GetWindowLongW(i $BgBitmap, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $BgBitmap, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnDragMove
  nsDialogs::OnClick $BgBitmap $0

  ; 品牌 logo（青绿圆环+黄橙弧），顶部居中
  ${NSD_CreateBitmap} 230 40 220 60 ""
  Pop $LogoBitmap
  ${NSD_SetImage} $LogoBitmap "${BRANDLOGO}" $LogoHandle

  ${NSD_CreateLabel} 42 202 600 24 "$INSTDIR"
  Pop $ConfirmPathLabel
  CreateFont $0 "Microsoft YaHei" 10 400
  SendMessage $ConfirmPathLabel ${WM_SETFONT} $0 0
  SetCtlColors $ConfirmPathLabel ${THEME_TEXT} ${THEME_SURFACE}

  SectionGetSize 0 $0
  IntOp $1 $0 / 1024
  ${If} $1 > 0
    StrCpy $R0 "约 $1 MB（不含运行时缓存）"
  ${Else}
    StrCpy $R0 "$0 KB（不含运行时缓存）"
  ${EndIf}
  ${NSD_CreateLabel} 42 294 600 28 ""
  Pop $ConfirmSizeLabel
  SendMessage $ConfirmSizeLabel ${WM_SETTEXT} 0 "STR:$R0"
  CreateFont $0 "Microsoft YaHei" 10 400
  SendMessage $ConfirmSizeLabel ${WM_SETFONT} $0 0
  SetCtlColors $ConfirmSizeLabel ${THEME_TEXT} ${THEME_SURFACE}

  ${NSD_CreateLabel} 42 332 600 22 "注：若系统尚未安装 WebView2 运行时，安装程序将自动为其安装（无需手动操作）。"
  Pop $0
  CreateFont $1 "Microsoft YaHei" 9 400
  SendMessage $0 ${WM_SETFONT} $1 0
  SetCtlColors $0 ${THEME_TEXT_DIM} ${THEME_SURFACE}

  ${NSD_CreateBitmap} 510 400 140 40 ""
  Pop $InstallBtn
  ${NSD_SetImage} $InstallBtn "${INSTALLBTN}" $InstallBtnHandle
  System::Call 'user32::GetWindowLongW(i $InstallBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $InstallBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnInstallClick
  nsDialogs::OnClick $InstallBtn $0

  ${NSD_CreateBitmap} 350 400 140 40 ""
  Pop $CancelBtn
  ${NSD_SetImage} $CancelBtn "${BACKBTN}" $CancelBtnHandle
  System::Call 'user32::GetWindowLongW(i $CancelBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $CancelBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 OnBackClick
  nsDialogs::OnClick $CancelBtn $0

  ; 强制 z-order：背景图沉底，所有交互控件置顶，否则按钮/标签会被背景位图盖住
  System::Call 'user32::SetWindowPos(i $BgBitmap, i 1, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $LogoBitmap, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $ConfirmPathLabel, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $ConfirmSizeLabel, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $InstallBtn, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::SetWindowPos(i $CancelBtn, i 0, i 0, i 0, i 0, i 0, i ${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOACTIVATE}) i .r0'

  Call HideMUIHeader
  Call HideDefaultButtons
  nsDialogs::Show
FunctionEnd

Function OnBackClick
  GetDlgItem $0 $HWNDPARENT 3
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd

Function OnInstallClick
  ${If} $INSTDIR == ""
    MessageBox MB_OK|MB_ICONEXCLAMATION "请选择安装位置。"
    Return
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd

Function OnCancelClick
  MessageBox MB_YESNO|MB_ICONQUESTION "确定要取消安装吗？" IDYES doCancel IDNO doAbort
  doCancel:
    ; 可靠取消：点击安装器真正的“取消”按钮（DlgItem 2），由 NSIS 走内置 abort 流程退出。
    ; 注意：nsDialogs 点击回调里直接 Quit 常被消息循环吞掉不生效；BM_CLICK 取消按钮是稳妥做法。
    GetDlgItem $0 $HWNDPARENT 2
    SendMessage $0 ${BM_CLICK} 0 0
    Return
  doAbort:
FunctionEnd

Function BSchemeWelcomeLeave
  ; 离开欢迎页前再保险一次：把路径框内容同步到 $INSTDIR
  System::Call 'user32::GetWindowTextW(i $PathEdit, t .r0, i ${NSIS_MAX_STRLEN}) i .r1'
  Pop $0
  ${If} $0 != ""
    StrCpy $INSTDIR $0
  ${EndIf}
FunctionEnd

Function BConfirmLeave
FunctionEnd

Function InstFilesPre
  ; 安装进度页预处理：此处不能放 ShowInstDetails，该指令需放在段外全局
FunctionEnd

Function InstFilesShow
  Call SetBorderless
  System::Call 'user32::GetSystemMetrics(i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_FRAMECHANGED}|${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'
  SetCtlColors $HWNDPARENT ${THEME_TEXT} ${THEME_APP_BG}

  ; 创建全屏深色背景 Static，HWND_BOTTOM 沉底，覆盖 NSIS 默认白底
  System::Call 'user32::CreateWindowExW(i 0, w "Static", w "", i ${WS_CHILD}|${WS_VISIBLE}|${SS_BITMAP}, i 0, i 0, i 680, i 480, i $HWNDPARENT, i 0, i 0, i 0) i .r0'
  StrCpy $InstFilesBg $0
  SetCtlColors $InstFilesBg ${THEME_TEXT} ${THEME_APP_BG}
  System::Call 'user32::SetWindowPos(i $InstFilesBg, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::InvalidateRect(i $InstFilesBg, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $InstFilesBg) i .r0'

  ; 隐藏默认标题(1037)、副标题(1038)、显示详情按钮(1027)
  GetDlgItem $0 $HWNDPARENT 1037
  ${If} $0 != 0
    ShowWindow $0 ${SW_HIDE}
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1038
  ${If} $0 != 0
    ShowWindow $0 ${SW_HIDE}
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1027
  ${If} $0 != 0
    ShowWindow $0 ${SW_HIDE}
  ${EndIf}

  ; NSIS 7.1 instfiles 控件 ID：1004=进度条(msctls_progress32)，1006=当前动作文本(Static)
  ; 把它们从左上角移到窗口中央，并改颜色融入深色主题
  GetDlgItem $0 $HWNDPARENT 1006
  ${If} $0 != 0
    System::Call 'user32::SetWindowPos(i $0, i 0, i 140, i 185, i 400, i 24, i ${SWP_SHOWWINDOW}) i .r0'
    CreateFont $1 "Microsoft YaHei" 10 400
    SendMessage $0 ${WM_SETFONT} $1 0
    SetCtlColors $0 ${THEME_TEXT} ${THEME_APP_BG}
  ${EndIf}

  GetDlgItem $0 $HWNDPARENT 1004
  ${If} $0 != 0
    System::Call 'user32::SetWindowPos(i $0, i 0, i 140, i 220, i 400, i 20, i ${SWP_SHOWWINDOW}) i .r0'
    SendMessage $0 ${PBM_SETBARCOLOR} 0 ${THEME_ACCENT}
    SendMessage $0 ${PBM_SETBKCOLOR} 0 ${THEME_SURFACE}
  ${EndIf}

  ; 额外加一个居中的"正在安装..."状态标签，即使 1006 不工作也有文字
  ${NSD_CreateLabel} 140 240 400 24 "正在安装 GenHub，请稍候..."
  Pop $0
  ${If} $0 != error
    CreateFont $1 "Microsoft YaHei" 10 400
    SendMessage $0 ${WM_SETFONT} $1 0
    SetCtlColors $0 ${THEME_TEXT_DIM} ${THEME_APP_BG}
  ${EndIf}

  Call HideDefaultButtons
FunctionEnd

Function InstFilesLeave
FunctionEnd

Function DetectWebView2
  StrCpy $WebView2Installed "0"
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients${WEBVIEW2_GUID}" "pv"
  ${If} $0 != ""
    StrCpy $WebView2Installed "1"
  ${EndIf}
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients${WEBVIEW2_GUID}" "pv"
  ${If} $0 != ""
    StrCpy $WebView2Installed "1"
  ${EndIf}
FunctionEnd

Function CheckRunningApp
  FindWindow $0 "" "${PRODUCTNAME}"
  ${If} $0 == 0
    Goto doneInstallCheck
  ${EndIf}
  ; 跳过卸载器/安装器自己的窗口（标题也含 GenHub）
  System::Call "user32::GetWindowThreadProcessId(i r0, *i .r1) i .r2"
  System::Call "kernel32::GetCurrentProcessId() i .r3"
  ${If} $1 == $3
    Goto doneInstallCheck
  ${EndIf}

  MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "${PRODUCTNAME} 正在运行，点击「确定」将自动关闭并继续安装，点击「取消」停止安装。" IDOK killApp IDCANCEL cancelInstall
  killApp:
    Push $1
    SendMessage $0 ${WM_CLOSE} 0 0
    Sleep 2000
    Pop $1
    IntFmt $5 "%d" $1
    ExecWait 'taskkill /PID $5 /F' $4
    Sleep 500
    Goto doneInstallCheck
  cancelInstall:
    Abort
  doneInstallCheck:
FunctionEnd

Section "安装" SecInstall
  Call CheckRunningApp

  ; 64位系统：关闭 WOW64 文件系统重定向 + 写64位注册表视图，
  ; 确保真正装到 C:\Program Files\GenHub（而非被重定向到 Program Files (x86)）。
  ${If} ${RunningX64}
    SetRegView 64
    ${DisableX64FSRedirection}
  ${EndIf}

  Call DetectWebView2
  ${If} $WebView2Installed != "1"
    DetailPrint "正在安装 WebView2 运行时（仅首次需要，请稍候）..."
    InitPluginsDir
    File "/oname=$PLUGINSDIR\MicrosoftEdgeWebView2RuntimeInstallerX64.exe" "${WEBVIEW2INST}"
    ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebView2RuntimeInstallerX64.exe" /silent /install' $0
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "WebView2 运行时安装未完成（返回码 $0）。若启动 ${PRODUCTNAME} 时提示缺少 WebView2，请前往 https://go.microsoft.com/fwlink/p/?LinkId=2093437 下载安装后重试。"
    ${EndIf}
  ${EndIf}

  SetOutPath "$INSTDIR"
  DetailPrint "正在解压文件..."
  File "${MAINBINARYSRCPATH}"
  File "${LIBSRCPATH}"
  File "${ICONSRCPATH}"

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
  SectionGetSize 0 $0
  WriteRegDWORD HKLM "${UNINSTKEY}" "EstimatedSize" $0

  CreateShortCut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
  CreateDirectory "$SMPROGRAMS\${PRODUCTNAME}"
  CreateShortCut "$SMPROGRAMS\${PRODUCTNAME}\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe" "" "$INSTDIR\${MAINBINARYNAME}.exe" 0
  CreateShortCut "$SMPROGRAMS\${PRODUCTNAME}\卸载 ${PRODUCTNAME}.lnk" "$INSTDIR\uninstall.exe"

  DetailPrint "安装完成！"

  ; 恢复 WOW64 重定向与32位注册表视图（仅64位系统执行过）
  ${If} ${RunningX64}
    ${EnableX64FSRedirection}
    SetRegView 32
  ${EndIf}
SectionEnd

Function un.SetBorderless
  ; 卸载页独立去边框逻辑（NSIS 卸载段不能 Call 安装函数）
  StrCpy $WinStyle -2147483648
  IntOp $WinStyle $WinStyle | ${WS_VISIBLE}
  IntOp $WinStyle $WinStyle | ${WS_CLIPSIBLINGS}
  IntOp $WinStyle $WinStyle | ${WS_CLIPCHILDREN}
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_STYLE}, i $WinStyle) i .r0'
  System::Call 'user32::SetWindowLongW(i $HWNDPARENT, i ${GWL_EXSTYLE}, i 0) i .r0'
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i 0, i 0, i 0, i 0, i ${SWP_FRAMECHANGED}|${SWP_NOMOVE}|${SWP_NOSIZE}|${SWP_NOZORDER}|${SWP_NOACTIVATE}) i .r0'
  System::Call 'user32::RedrawWindow(i $HWNDPARENT, i 0, i 0, i ${RDW_INVALIDATE}|${RDW_ERASE}|${RDW_FRAME}|${RDW_UPDATENOW}) i .r0'
  GetDlgItem $DefaultBtn $HWNDPARENT 1
  ${If} $DefaultBtn != 0
    System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -1000, i -1000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  GetDlgItem $DefaultBtn $HWNDPARENT 2
  ${If} $DefaultBtn != 0
    System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -1000, i -1000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  GetDlgItem $DefaultBtn $HWNDPARENT 3
  ${If} $DefaultBtn != 0
    System::Call 'user32::SetWindowPos(i $DefaultBtn, i 0, i -1000, i -1000, i 1, i 1, i ${SWP_HIDEWINDOW}) i .r0'
  ${EndIf}
  System::Call 'user32::GetSystemMetrics(i 0) i .r0'
  System::Call 'user32::GetSystemMetrics(i 1) i .r1'
  IntOp $2 $0 - 680
  IntOp $2 $2 / 2
  IntOp $3 $1 - 480
  IntOp $3 $3 / 2
  System::Call 'user32::SetWindowPos(i $HWNDPARENT, i 0, i r2, i r3, i 680, i 480, i ${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::SetWindowPos(i $UnDialog, i 0, i 0, i 0, i 680, i 480, i ${SWP_NOZORDER}|${SWP_SHOWWINDOW}) i .r0'
FunctionEnd

Function un.CheckRunningApp
  StrCpy $UnAppPID "0"
  ; 枚举所有顶层窗口，找出标题以 GenHub 开头、且非卸载器自身的窗口
  System::Call 'user32::GetWindow(i 0, i 0) i .r0'
  enumLoop:
    ${If} $r0 == 0
      Goto enumDone
    ${EndIf}
    System::Call 'user32::GetWindowTextA(i r0, t .r1, i 256) i .r2'
    ${If} $r2 > 0
      StrCpy $r3 "$r1" 6
      ${If} $r3 == "${PRODUCTNAME}"
        System::Call "user32::GetWindowThreadProcessId(i r0, *i .r4) i .r5"
        System::Call "kernel32::GetCurrentProcessId() i .r6"
        ${If} $r4 != $r6
          StrCpy $UnAppPID $r4
          Goto enumFound
        ${EndIf}
      ${EndIf}
    ${EndIf}
    System::Call 'user32::GetWindow(i r0, i 2) i .r0'
    Goto enumLoop
  enumFound:
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "${PRODUCTNAME} 正在运行，点击「确定」将自动关闭并继续卸载，点击「取消」停止卸载。" IDOK killApp IDCANCEL cancelUninstall
    killApp:
      SendMessage $r0 ${WM_CLOSE} 0 0
      Sleep 2000
      IntFmt $5 "%d" $UnAppPID
      ExecWait 'taskkill /PID $5 /F' $4
      Sleep 500
      Goto enumDone
    cancelUninstall:
      Abort
  enumDone:
FunctionEnd

; ---------------- 卸载确认页 ----------------
Function un.ConfirmPage
  Call un.CheckRunningApp

  nsDialogs::Create 1018
  Pop $UnDialog
  ${If} $UnDialog == error
    MessageBox MB_OK|MB_ICONSTOP "无法创建卸载界面，请重试。"
    Abort
  ${EndIf}
  Call un.SetBorderless

  ${NSD_CreateBitmap} 0 0 680 480 ""
  Pop $UnBgBitmap
  ${NSD_SetImage} $UnBgBitmap "${UNINSTBG}" $UnBgBitmapHandle
  System::Call 'user32::SetWindowPos(i $UnBgBitmap, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $UnBgBitmap, i ${SW_HIDE}) i .r0'
  System::Call 'user32::ShowWindow(i $UnBgBitmap, i ${SW_SHOW}) i .r0'
  System::Call 'user32::InvalidateRect(i $UnBgBitmap, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $UnBgBitmap) i .r0'

  ${NSD_CreateLabel} 42 202 600 24 "$INSTDIR"
  Pop $0
  CreateFont $1 "Microsoft YaHei" 10 400
  SendMessage $0 ${WM_SETFONT} $1 0
  SetCtlColors $0 ${THEME_TEXT} ${THEME_SURFACE}

  ${NSD_CreateCheckbox} 46 296 580 26 "同时删除用户数据和配置文件（聊天记录、AI 历史等，删除后不可恢复）"
  Pop $UnChk
  CreateFont $1 "Microsoft YaHei" 9 400
  SendMessage $UnChk ${WM_SETFONT} $1 0
  SetCtlColors $UnChk ${THEME_TEXT} ${THEME_SURFACE}

  ${NSD_CreateBitmap} 510 400 140 40 ""
  Pop $UnUninstallBtn
  ${NSD_SetImage} $UnUninstallBtn "${UNINSTALLBTN}" $UnUninstallBtnHandle
  System::Call 'user32::GetWindowLongW(i $UnUninstallBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $UnUninstallBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 un.OnUninstallClick
  nsDialogs::OnClick $UnUninstallBtn $0

  ${NSD_CreateBitmap} 350 400 140 40 ""
  Pop $UnCancelBtn
  ${NSD_SetImage} $UnCancelBtn "${CANCELBTN}" $UnCancelBtnHandle
  System::Call 'user32::GetWindowLongW(i $UnCancelBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $UnCancelBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 un.OnUnCancelClick
  nsDialogs::OnClick $UnCancelBtn $0

  nsDialogs::Show
FunctionEnd

Function un.OnUninstallClick
  ${NSD_GetState} $UnChk $0
  ${If} $0 == 1
    StrCpy $UnDeleteUser "1"
  ${Else}
    StrCpy $UnDeleteUser "0"
  ${EndIf}
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd

Function un.OnUnCancelClick
  MessageBox MB_YESNO|MB_ICONQUESTION "确定要取消卸载吗？" IDNO cancelKeep
    Quit
  cancelKeep:
FunctionEnd

; ---------------- 卸载进度/完成页 ----------------
Function un.ProgressPage
  nsDialogs::Create 1018
  Pop $UnDialog
  Call un.SetBorderless

  ${NSD_CreateBitmap} 0 0 680 480 ""
  Pop $UnBgBitmap
  ${NSD_SetImage} $UnBgBitmap "${PROGRESSBG}" $UnBgBitmapHandle
  System::Call 'user32::SetWindowPos(i $UnBgBitmap, i 1, i 0, i 0, i 680, i 480, i ${SWP_SHOWWINDOW}) i .r0'
  System::Call 'user32::ShowWindow(i $UnBgBitmap, i ${SW_HIDE}) i .r0'
  System::Call 'user32::ShowWindow(i $UnBgBitmap, i ${SW_SHOW}) i .r0'
  System::Call 'user32::InvalidateRect(i $UnBgBitmap, i 0, i 1) i .r0'
  System::Call 'user32::UpdateWindow(i $UnBgBitmap) i .r0'

  ${NSD_CreateLabel} 42 304 600 24 "准备中…"
  Pop $UnStatusLabel
  CreateFont $0 "Microsoft YaHei" 10 400
  SendMessage $UnStatusLabel ${WM_SETFONT} $0 0
  SetCtlColors $UnStatusLabel ${THEME_TEXT} ${THEME_SURFACE}

  nsDialogs::CreateControl "msctls_progress32" "${WS_CHILD}|${WS_VISIBLE}|${PBS_SMOOTH}" 0 28 251 624 24 ""
  Pop $UnProgress
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETRANGE32}, i 0, i 100) i .r0'
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETPOS}, i 0, i 0) i .r0'

  ${NSD_CreateBitmap} 510 400 140 40 ""
  Pop $UnFinishBtn
  ${NSD_SetImage} $UnFinishBtn "${FINISHB}" $UnFinishBtnHandle
  System::Call 'user32::GetWindowLongW(i $UnFinishBtn, i ${GWL_STYLE}) i .r0'
  IntOp $0 $0 | ${SS_NOTIFY}
  System::Call 'user32::SetWindowLongW(i $UnFinishBtn, i ${GWL_STYLE}, i $0) i .r0'
  GetFunctionAddress $0 un.OnFinishClick
  nsDialogs::OnClick $UnFinishBtn $0
  System::Call 'user32::ShowWindow(i $UnFinishBtn, i ${SW_HIDE}) i .r0'

  GetFunctionAddress $0 un.DoUninstall
  nsDialogs::CreateTimer $0 50
  nsDialogs::Show
FunctionEnd

Function un.DoUninstall
  GetFunctionAddress $0 un.DoUninstall
  nsDialogs::KillTimer $0

  ${If} $UnAppPID != "0"
    ExecWait 'taskkill /PID $UnAppPID /F' $2
  ${EndIf}
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETPOS}, i 10, i 0) i .r0'
  SendMessage $UnStatusLabel ${WM_SETTEXT} 0 "STR:正在停止 GenHub 进程…"
  Sleep 300

  RMDir /r "$INSTDIR"
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETPOS}, i 45, i 0) i .r0'
  SendMessage $UnStatusLabel ${WM_SETTEXT} 0 "STR:正在删除程序文件…"

  Delete "$DESKTOP\${PRODUCTNAME}.lnk"
  RMDir /r "$SMPROGRAMS\${PRODUCTNAME}"
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETPOS}, i 70, i 0) i .r0'
  SendMessage $UnStatusLabel ${WM_SETTEXT} 0 "STR:正在删除快捷方式…"

  DeleteRegKey HKLM "${UNINSTKEY}"
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETPOS}, i 85, i 0) i .r0'
  SendMessage $UnStatusLabel ${WM_SETTEXT} 0 "STR:正在清理注册表…"
  Sleep 200

  ${If} $UnDeleteUser == "1"
    RMDir /r "$APPDATA\${MANUFACTURER}\${PRODUCTNAME}"
    RMDir /r "$LOCALAPPDATA\${MANUFACTURER}\${PRODUCTNAME}"
    RMDir "$APPDATA\${MANUFACTURER}"
    RMDir "$LOCALAPPDATA\${MANUFACTURER}"
  ${EndIf}
  System::Call 'user32::SendMessage(i $UnProgress, i ${PBM_SETPOS}, i 100, i 0) i .r0'
  SendMessage $UnStatusLabel ${WM_SETTEXT} 0 "STR:GenHub 已成功卸载。"
  System::Call 'user32::ShowWindow(i $UnFinishBtn, i ${SW_SHOW}) i .r0'
FunctionEnd

Function un.OnFinishClick
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${BM_CLICK} 0 0
FunctionEnd

Section "Uninstall"
SectionEnd
