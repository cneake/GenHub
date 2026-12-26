# 本地软件调用（App Control）

让 GenHub 发现本机已安装的桌面软件、读懂它的用途，并启动它（带参数 / 打开文件 / 打开网址）来帮用户完成任务。适用于"用某个软件帮我把这事办了"类需求。

## 何时使用

当用户想"用电脑上的某个程序"完成一件事，例如：
- 打开/编辑某个文件（"用记事本看看这个 log""用 Excel 打开这表"）
- 压缩/解压、格式转换、播放音视频、看图修图
- 启动某个常用软件（微信、浏览器、IDE、游戏启动器等）
- 用默认程序打开一个网址、文档、压缩包
- 在后台静默跑一个命令行工具（python 脚本、node 工具、CLI 工具），**不弹黑框、不阻塞对话**

**不要**用于：需要在软件界面里精细点击/填表的复杂 GUI 操作（本技能只负责"启动 + 传参/打开目标"，不接管界面交互）。

## 三步工作流（先懂再用）

### 第 1 步：发现 —— 列出本机可启动的软件
先用 `discover_apps.ps1` 拿到 `名称 / 可执行文件路径 / 发行商 / 版本`，再决定用哪个。不要凭猜的路径去启动，先用这一步确认软件确实装了、拿到真实 exe 路径。

### 第 2 步：理解 —— 判断这个软件能干什么
- 看 `Publisher` + `Name` 推断用途（如 "7-Zip" → 压缩解压；"Chrome" → 浏览器）。
- 用 `app_info.ps1` 拿到该软件的元数据与是否正在运行，确认它就是你想要的那个（避免同名/山寨）。
- 把用户任务映射到"该用哪个软件 + 要不要带文件/参数"。例如用户说"解压这个 zip" → 7-Zip 的 `7zFM.exe` 直接打开该 zip 文件即可。

### 第 3 步：执行 —— 启动软件去完成任务
按"启动方式"选一种，**默认走静默后台**：

| 启动方式 | 用法 | 何时用 |
|---|---|---|
| **用某软件打开文件/网址** | `launch_app.ps1 -Name "Notepad" -File "C:\log.txt"` | 最常见；GUI 程序正常显示 |
| **直接启动软件** | `launch_app.ps1 -Name "WeChat"` | 只把软件跑起来 |
| **带命令行参数启动** | `launch_app.ps1 -Executable "7z.exe" -Args "x -y a.zip -oD:\out"` | 软件支持 CLI 时 |
| **后台跑脚本/CLI（静默）** | `launch_app.ps1 -Executable python.exe -Args "run.py"` | 不弹黑框、不阻塞（默认行为） |
| **需要等程序跑完再继续** | 上面 + 加 `-Wait` | 同步等待退出码 |

> **关键：`-Silent` 默认开启。**
> - 控制台程序（python / node / cmd 工具）：**黑框自动隐藏**，进程后台运行，立即返回 `Pid`。
> - GUI 程序（微信 / Notepad / 浏览器）：**窗口保持可见**（我们不会把用户要看的界面藏起来）。
> - 想关掉这个行为：在命令行加 `-Silent:$false`，或显式用 `-WindowStyle Minimized/Hidden` 控制。

> **捕获控制台程序的输出**：本技能不重定向 stdout（PowerShell 5.1 在某些环境下重定向子进程流不稳定）。让被启动的程序**自己**写日志文件，比如：
> `launch_app.ps1 -Executable python.exe -Args "run.py > C:\out.log 2>&1"`

## 命令参考（通过 run_command 执行，Windows）

> 技能包内 `scripts/` 下提供了 `discover_apps.ps1` / `app_info.ps1` / `launch_app.ps1`，**推荐直接调用它们**，已处理环境去重、exe 路径解析、console/GUI 自动判别。
>
> 调用方式：
> ```powershell
> powershell -NoProfile -ExecutionPolicy Bypass -File "<技能安装目录>\scripts\launch_app.ps1" -Name "Notepad" -File "C:\log.txt"
> ```
> 若 skills 目录不可定位，下方给出可粘贴的等价内联命令（自包含、不依赖路径）。

### A. 发现已装软件（内联等价）
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "$a=@{};$s=New-Object -ComObject WScript.Shell;'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'|%{Get-ItemProperty $_ -EA 0|?{$_.DisplayName}|%{$ic=[string]$_.DisplayIcon;$ex=($ic-split ',')[0];if($ex-and(Test-Path $ex)-and$ex-match '\.exe$'){$a[$_.DisplayName]=[pscustomobject]@{Name=$_.DisplayName;Executable=$ex.Trim();Publisher=[string]$_.Publisher;Version=[string]$_.DisplayVersion}}}}};$a.Values|Sort-Object Name|ConvertTo-Json -Compress"
```

### B. 解析某个软件的 exe 路径（内联等价）
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "$n='微信';$s=New-Object -ComObject WScript.Shell;$ex=$null;@(\"$env:ProgramData\Microsoft\Windows\Start Menu\Programs\",\"$env:APPDATA\Microsoft\Windows\Start Menu\Programs\")|%{if(Test-Path $_){Get-ChildItem $_ -Recurse -Filter *.lnk -EA 0|%{$l=$s.CreateShortcut($_.FullName);if($l.TargetPath-match '\.exe$'){$nm=[IO.Path]::GetFileNameWithoutExtension($_.BaseName);if($nm-like \"*$n*\"-or$n-like \"*$nm*\"){$ex=$l.TargetPath.Trim()}}}}};if($ex){Start-Process -FilePath $ex}else{Write-Error '未找到可启动的软件'}"
```

### C. 启动软件（内联等价）
```powershell
# 1) 用某软件打开文件/网址（最常用）
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath 'C:\Windows\System32\notepad.exe' -ArgumentList 'C:\Users\Administrator\a.txt'"

# 2) 按名启动软件（自动解析 exe）
powershell -NoProfile -ExecutionPolicy Bypass -Command "$n='微信';$s=New-Object -ComObject WScript.Shell;$ex=$null;@(\"$env:ProgramData\Microsoft\Windows\Start Menu\Programs\",\"$env:APPDATA\Microsoft\Windows\Start Menu\Programs\")|%{if(Test-Path $_){Get-ChildItem $_ -Recurse -Filter *.lnk -EA 0|%{$l=$s.CreateShortcut($_.FullName);if($l.TargetPath-match '\.exe$'){$nm=[IO.Path]::GetFileNameWithoutExtension($_.BaseName);if($nm-like \"*$n*\"-or$n-like \"*$nm*\"){$ex=$l.TargetPath.Trim()}}}}};if($ex){Start-Process -FilePath $ex}else{Write-Error '未找到可启动的软件'}"

# 3) 打开网址（默认浏览器）
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath 'https://agent.eake.cn'"

# 4) 静默后台启动控制台程序（不弹黑框、不阻塞；GUI 程序窗口仍可见）
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath 'C:\Python\python.exe' -ArgumentList 'C:\run.py' -WindowStyle Hidden"

# 5) 提权启动（会弹 UAC，谨慎使用）
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath 'C:\Windows\System32\notepad.exe' -Verb RunAs"

# 6) 同步等待程序跑完（带退出码）
powershell -NoProfile -ExecutionPolicy Bypass -Command "$p=Start-Process -FilePath 'C:\Python\python.exe' -ArgumentList 'C:\run.py' -Wait -PassThru;Write-Output $p.ExitCode"
```

## 安全与权限提示

- 这些命令走 agent 的 `run_command`（cmd/powershell），**危险操作需用户在弹窗里批准**，不要静默执行。
- `-Verb RunAs`（提权）会触发系统 UAC 弹窗；非必要不提权，且务必先告知用户。
- 启动 GUI 程序是异步的，命令会立刻返回，**不要**假设启动后界面已就绪再去操作它（本技能不接管界面点击）。
- 解析出的 `Executable` 偶尔是卸载程序（如某些软件的 `Uninstall.exe`）。若发现路径像卸载器而非主程序，优先用开始菜单快捷方式解析出的 exe，或向用户确认后再启动。
- 默认静默意味着控制台黑框自动隐藏 —— 这是用户友好的默认，但若用户在"调试脚本时想看实时输出"，需要传 `-Silent:$false` 自己接管控制台窗口。

## 示例

**例 1：解压 zip**
> 用户："帮我把桌面这个 report.zip 解压到 D 盘"
→ 第 1 步发现：找到 7-Zip（Executable=`E:\Program Files\7-Zip\7zFM.exe`）
→ 第 2 步理解：7-Zip 是压缩工具，能用它打开 zip
→ 第 3 步执行：`launch_app.ps1 -Name "7-Zip" -File "C:\Users\Administrator\Desktop\report.zip"`
→ 向用户说明：已用 7-Zip 打开该压缩包，在弹出的窗口里点"解压到"选 D 盘即可。

**例 2：后台跑 python 脚本，不弹黑框、不阻塞**
> 用户："帮我后台跑这个爬虫，跑完不用管"
→ 第 1 步发现：找到 Python（`C:\Python\python.exe`）
→ 第 3 步执行：`launch_app.ps1 -Executable "C:\Python\python.exe" -Args "C:\spider.py"`
→ 立即返回 Pid，用户可以继续对话。脚本让 spider 自己写日志到文件。

**例 3：用默认浏览器打开网址**
> 用户："打开首页看看"
→ 直接：`-File "https://agent.eake.cn"`，无 -Name → 用系统默认浏览器打开。
