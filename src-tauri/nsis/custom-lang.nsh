; Custom Chinese language strings for Tauri NSIS
; This file overrides Tauri's custom messages for SimpChinese

; ── Tauri 自定义 key ─────────────────────────────
LangString addOrReinstall ${LANG_SIMPCHINESE} "添加/重新安装组件"
LangString alreadyInstalled ${LANG_SIMPCHINESE} "已安装"
LangString alreadyInstalledLong ${LANG_SIMPCHINESE} "${PRODUCTNAME} ${VERSION} 已安装。选择要执行的操作，然后点击“下一步”继续。"
LangString appRunning ${LANG_SIMPCHINESE} "{{product_name}} 正在运行！请先关闭它，然后重试。"
LangString appRunningOkKill ${LANG_SIMPCHINESE} "{{product_name}} 正在运行！$\n点击“确定”强制关闭"
LangString chooseMaintenanceOption ${LANG_SIMPCHINESE} "选择要执行的维护选项。"
LangString choowHowToInstall ${LANG_SIMPCHINESE} "选择安装 ${PRODUCTNAME} 的方式。"
LangString createDesktop ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString dontUninstall ${LANG_SIMPCHINESE} "不要卸载"
LangString dontUninstallDowngrade ${LANG_SIMPCHINESE} "不要卸载（此安装程序禁用了不卸载直接降级）"
LangString failedToKillApp ${LANG_SIMPCHINESE} "无法关闭 {{product_name}}。请先关闭它，然后重试"
LangString installingWebview2 ${LANG_SIMPCHINESE} "正在安装 WebView2..."
LangString newerVersionInstalled ${LANG_SIMPCHINESE} "已安装较新版本的 ${PRODUCTNAME}！不建议安装旧版本。如果确实要安装此旧版本，建议先卸载当前版本。选择要执行的操作，然后点击“下一步”继续。"
LangString older ${LANG_SIMPCHINESE} "较旧"
LangString olderOrUnknownVersionInstalled ${LANG_SIMPCHINESE} "系统上已安装 $R4 版本的 ${PRODUCTNAME}。建议在安装前卸载当前版本。选择要执行的操作，然后点击“下一步”继续。"
LangString silentDowngrades ${LANG_SIMPCHINESE} "此安装程序禁用了降级，无法使用静默安装程序继续，请改用图形界面安装程序。$\n"
LangString unableToUninstall ${LANG_SIMPCHINESE} "无法卸载！"
LangString uninstallApp ${LANG_SIMPCHINESE} "卸载 ${PRODUCTNAME}"
LangString uninstallBeforeInstalling ${LANG_SIMPCHINESE} "安装前卸载"
LangString unknown ${LANG_SIMPCHINESE} "未知"
LangString webview2AbortError ${LANG_SIMPCHINESE} "安装 WebView2 失败！没有它应用程序无法运行。请尝试重新启动安装程序。"
LangString webview2DownloadError ${LANG_SIMPCHINESE} "错误：下载 WebView2 失败 - $0"
LangString webview2DownloadSuccess ${LANG_SIMPCHINESE} "WebView2 引导程序下载成功"
LangString webview2Downloading ${LANG_SIMPCHINESE} "正在下载 WebView2 引导程序..."
LangString webview2InstallError ${LANG_SIMPCHINESE} "错误：安装 WebView2 失败，退出代码 $1"
LangString webview2InstallSuccess ${LANG_SIMPCHINESE} "WebView2 安装成功"
LangString deleteAppData ${LANG_SIMPCHINESE} "删除应用程序数据"

; ── NSIS MUI 标准页文本覆盖（GenHub 品牌）────────────
; 欢迎页
LangString MUI_TEXT_WELCOME_INFO_TITLE ${LANG_SIMPCHINESE} "欢迎使用 GenHub 安装程序"
LangString MUI_TEXT_WELCOME_INFO_TEXT ${LANG_SIMPCHINESE} "本程序将引导您完成 GenHub 的安装。$\r$\n$\r$\nGenHub 是企业级 AI 智能体平台，支持多模型接入、Agent 工作流编排、工具调用与知识库。$\r$\n$\r$\n建议在安装前关闭其他应用程序，避免需要重启。"
; 安装目录页
LangString MUI_TEXT_DIRECTORY_TITLE ${LANG_SIMPCHINESE} "选择安装位置"
LangString MUI_TEXT_DIRECTORY_SUBTITLE ${LANG_SIMPCHINESE} "选择 GenHub 的安装文件夹。"
; 正在安装
LangString MUI_TEXT_INSTALLING_TITLE ${LANG_SIMPCHINESE} "正在安装 GenHub"
LangString MUI_TEXT_INSTALLING_SUBTITLE ${LANG_SIMPCHINESE} "请稍候，GenHub 正在安装中。"
; 完成
LangString MUI_TEXT_FINISH_TITLE ${LANG_SIMPCHINESE} "GenHub 安装完成"
LangString MUI_TEXT_FINISH_SUBTITLE ${LANG_SIMPCHINESE} "安装程序已成功完成。"
LangString MUI_TEXT_FINISH_INFO_TITLE ${LANG_SIMPCHINESE} "GenHub 安装完成"
LangString MUI_TEXT_FINISH_INFO_TEXT ${LANG_SIMPCHINESE} "GenHub 已成功安装到您的电脑。$\r$\n$\r$\n点击“完成”关闭此窗口。$\r$\n$\r$\n首次启动时 Windows 可能会弹出 SmartScreen 蓝色窗口，请点“更多信息 → 仍要运行”。"
LangString MUI_TEXT_ABORT_TITLE ${LANG_SIMPCHINESE} "GenHub 安装已中止"
LangString MUI_TEXT_ABORT_SUBTITLE ${LANG_SIMPCHINESE} "安装未成功完成。"

; ── MUI 按钮文字（中文）─────────────────────────
LangString MUI_BUTTONTEXT_FINISH ${LANG_SIMPCHINESE} "完成"
LangString MUI_BUTTONTEXT_CANCEL ${LANG_SIMPCHINESE} "取消"
LangString MUI_BUTTONTEXT_CLOSE ${LANG_SIMPCHINESE} "关闭"
LangString MUI_BUTTONTEXT_NEXT ${LANG_SIMPCHINESE} "下一步"
LangString MUI_BUTTONTEXT_BACK ${LANG_SIMPCHINESE} "上一步"

; ── 顶部安装/卸载提示 ─────────────────────────
LangString MUI_UNTEXT_UNINSTALL_TITLE ${LANG_SIMPCHINESE} "卸载 GenHub"
LangString MUI_UNTEXT_UNINSTALL_SUBTITLE ${LANG_SIMPCHINESE} "选择要从电脑卸载 GenHub 的方式。"
