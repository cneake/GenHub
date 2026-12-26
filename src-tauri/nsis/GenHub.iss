; GenHub 安装程序 - Inno Setup 版（深色 modern 向导）
; 用 Inno 原生向导从结构上解决 NSIS 版的痛点：
;   白边/页头残留、协议文本被选中闪动、无法选择安装目录、安装进度页白板/黑屏。
; 流程：欢迎 -> 许可协议 -> 选择目录 -> 准备安装 -> 安装中 -> 完成

#define MyAppName "GenHub"
#define MyAppVersion "0.1.8"
#define MyAppVerBuild "0.1.8.0"
#define MyAppPublisher "genhub"
#define MyAppExeName "app.exe"

[Setup]
; 基本信息
AppId={{1F2A3B4C-5D6E-7F80-9A0B-C1D2E3F4A5B6}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://agent.eake.cn/genhub-cn/
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=no

; 输出
OutputDir=D:\codexhubcn\cc-switch-clone\src-tauri\nsis\dist
OutputBaseFilename=GenHub_0.1.8_x64-setup
SetupIconFile=D:\codexhubcn\cc-switch-clone\src-tauri\nsis\installer-icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
LZMAAlgorithm=1
LZMADictionarySize=24

; 外观：modern 向导，完全跟随 Windows 系统主题（A方案：系统深色→安装器自动全深，零破绽）
WizardStyle=modern
WizardResizable=no
WizardImageFile=D:\codexhubcn\cc-switch-clone\src-tauri\nsis\wizard-image.bmp
; WizardSmallImageFile 留空：避免浅色标题栏下深色小图不可见
LicenseFile=D:\codexhubcn\cc-switch-clone\src-tauri\nsis\license.txt

; 架构与管理员
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=admin
CloseApplications=yes
CloseApplicationsFilter=*.exe
RestartApplications=no

; 版本信息
VersionInfoVersion={#MyAppVerBuild}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} 安装程序
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
VersionInfoCopyright={#MyAppPublisher}

; 中文界面
ShowLanguageDialog=auto

[Languages]
Name: "chinese"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "快捷方式:"; Flags: checkedonce

[Files]
; 主程序文件（与 NSIS 版一致：app.exe + app_lib.dll + icon.ico）
Source: "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\app_lib.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "D:\codexhubcn\cc-switch-clone\src-tauri\target\release\resources\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

; WebView2 离线安装器（仅首次、未安装时才运行）；装完即删，不写盘
Source: "D:\codexhubcn\cc-switch-clone\src-tauri\nsis\MicrosoftEdgeWebView2RuntimeInstallerX64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

[Icons]
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"

[Run]
Filename: "{tmp}\MicrosoftEdgeWebView2RuntimeInstallerX64.exe"; Parameters: "/silent /install"; StatusMsg: "正在安装 WebView2 运行时（仅首次需要，请稍候）..."; Flags: waituntilterminated skipifsilent; Check: not WebView2Installed

[UninstallDelete]
; 卸载时一并清理程序目录（用户数据默认保留，避免误删聊天/AI 历史）
Type: filesandordirs; Name: "{app}"

[Code]
// WebView2 固定运行时 GUID（仅用于是否已安装检测，与 AppId 无关）
const
  WV2_GUID = '{F3017226-FE2A-4295-8BDF-968B7CB1B2EA}';

function WebView2Installed(): Boolean;
var
  S: string;
begin
  Result := False;
  if RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients' + WV2_GUID, 'pv', S) then
    Result := True;
  if not Result then
    if RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients' + WV2_GUID, 'pv', S) then
      Result := True;
end;
