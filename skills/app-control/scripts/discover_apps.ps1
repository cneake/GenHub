# discover_apps.ps1 — 枚举本机已安装的、可启动的桌面软件
# 输出 JSON 数组：[{Name, Executable, Publisher, Version, InstallLocation, Source}]
# 用法： powershell -NoProfile -ExecutionPolicy Bypass -File discover_apps.ps1
$ErrorActionPreference = 'SilentlyContinue'
$apps = @{}

# 1) 开始菜单快捷方式 -> 真实 exe 路径（最适合启动）
$shell = New-Object -ComObject WScript.Shell
$startRoots = @(
        "$env:ProgramData\Microsoft\Windows\Start Menu\Programs",
        "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
    )
    foreach ($root in $startRoots) {
        if (-not (Test-Path $root)) { continue }
        Get-ChildItem -Path $root -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
            $lnk = $shell.CreateShortcut($_.FullName)
            $target = $lnk.TargetPath
            if ($target -and (Test-Path $target) -and $target -match '\.exe$') {
                $target = $target.Trim()
                $name = [System.IO.Path]::GetFileNameWithoutExtension($_.BaseName)
                if ($name -and -not $apps.ContainsKey($name)) {
                    $apps[$name] = [pscustomobject]@{
                        Name           = $name
                        Executable     = $target
                        Publisher      = ''
                        Version        = ''
                        InstallLocation = ''
                        Source         = 'StartMenu'
                    }
                }
            }
        }
    }

# 2) 注册表卸载项 -> 补发行商/版本/安装位置；并兜底没有快捷方式的 exe
$regPaths = @(
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKLM:\Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
foreach ($p in $regPaths) {
    Get-ItemProperty $p -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName } | ForEach-Object {
        $dn = $_.DisplayName
        if (-not $dn) { return }
        $key = $null
        foreach ($k in $apps.Keys) {
            if ($k -and ($k -like "*$dn*" -or $dn -like "*$k*")) { $key = $k; break }
        }
        if ($key) {
            if (-not $apps[$key].Publisher)       { $apps[$key].Publisher = [string]$_.Publisher }
            if (-not $apps[$key].Version)        { $apps[$key].Version = [string]$_.DisplayVersion }
            if (-not $apps[$key].InstallLocation -and $_.InstallLocation) { $apps[$key].InstallLocation = [string]$_.InstallLocation }
        } else {
            $icon = [string]$_.DisplayIcon
            $exe = ($icon -split ',')[0]
            if ($exe -and (Test-Path $exe) -and $exe -match '\.exe$') {
                $apps[$dn] = [pscustomobject]@{
                    Name            = $dn
                    Executable      = $exe
                    Publisher       = [string]$_.Publisher
                    Version         = [string]$_.DisplayVersion
                    InstallLocation = [string]$_.InstallLocation
                    Source          = 'Registry'
                }
            }
        }
    }
}

$apps.Values | Sort-Object Name | ConvertTo-Json -Compress
