# app_info.ps1 — 解析某个软件的启动路径与元数据，帮助"理解它能干什么"
# 用法：
#   powershell -NoProfile -ExecutionPolicy Bypass -File app_info.ps1 -Name "微信"
#   powershell -NoProfile -ExecutionPolicy Bypass -File app_info.ps1 -Executable "C:\...\notepad.exe"
param(
    [string]$Name,
    [string]$Executable
)

function Resolve-Exe([string]$n) {
    if (-not $n) { return $null }
    $shell = New-Object -ComObject WScript.Shell
    $roots = @(
        "$env:ProgramData\Microsoft\Windows\Start Menu\Programs",
        "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
    )
    foreach ($root in $roots) {
        if (-not (Test-Path $root)) { continue }
        Get-ChildItem $root -Recurse -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
            $lnk = $shell.CreateShortcut($_.FullName)
            if ($lnk.TargetPath -match '\.exe$') {
                $nm = [System.IO.Path]::GetFileNameWithoutExtension($_.BaseName)
                if ($nm -like "*$n*" -or $n -like "*$nm*") { return $lnk.TargetPath.Trim() }
            }
        }
    }
    return $null
}

if (-not $Executable) { $Executable = Resolve-Exe $Name }

if ($Name -and $Name.Length -gt 0) {
    $query = $Name
} else {
    $query = $Executable
}

$result = New-Object PSObject
$result | Add-Member -MemberType NoteProperty -Name Query -Value $query
$result | Add-Member -MemberType NoteProperty -Name Executable -Value $Executable
$result | Add-Member -MemberType NoteProperty -Name Found -Value ([bool]$Executable)
$result | Add-Member -MemberType NoteProperty -Name Publisher -Value ''
$result | Add-Member -MemberType NoteProperty -Name Version -Value ''
$result | Add-Member -MemberType NoteProperty -Name InstallLocation -Value ''
$result | Add-Member -MemberType NoteProperty -Name Running -Value $false
$result | Add-Member -MemberType NoteProperty -Name ProductName -Value ''

if ($Executable -and (Test-Path $Executable)) {
    $regPaths = @(
        'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKLM:\Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
    )
    foreach ($p in $regPaths) {
        Get-ItemProperty $p -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName } | ForEach-Object {
            $icon = [string]$_.DisplayIcon
            $exeCandidate = ($icon -split ',')[0]
            if ($exeCandidate -and $exeCandidate.Trim('"') -eq $Executable.Trim('"')) {
                $result.Publisher = [string]$_.Publisher
                $result.Version = [string]$_.DisplayVersion
                $result.InstallLocation = [string]$_.InstallLocation
                $result.ProductName = [string]$_.DisplayName
            }
        }
    }
    $bn = [System.IO.Path]::GetFileNameWithoutExtension($Executable)
    $result.Running = [bool](Get-Process -Name $bn -ErrorAction SilentlyContinue)
}

$result | ConvertTo-Json -Compress
