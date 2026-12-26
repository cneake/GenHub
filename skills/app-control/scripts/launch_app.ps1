# launch_app.ps1 - Launch a desktop app, optionally opening a file/URL or passing args.
# Usage:
#   Launch by name:            -Name "WeChat"
#   Launch + open file:        -Name "Notepad" -File "C:\tmp\a.txt"
#   Launch exe + args:         -Executable "C:\...\app.exe" -Args "--minimized"
#   Open URL (default browser):-File "https://agent.eake.cn"
#   Run as admin:              -Name "xx" -AsAdmin
#   Silent background (default on): -Name "Python" -File "run.py"   # console black window hidden, runs in background
#   Disable silent (show window):   -Name "WeChat" -Silent:$false
#   Explicit window style:     -Name "Notepad" -WindowStyle Minimized
#   Block until exit:          -Name "xx" -Wait
#
# Silent behavior:
#   - Console programs (python, node, cmd tools): the black console window is hidden and the
#     process runs in the background (default).
#   - GUI programs (WeChat, Notepad, browsers): window stays VISIBLE (we don't hide a GUI the
#     user needs to see). Pass -WindowStyle Hidden to force-hide a GUI if you really want.
#   To capture a console program's output, have the program write its own log file
#   (e.g. pass -Args "run.py > out.log 2>&1") - this script deliberately does NOT redirect
#   stdout, because PowerShell 5.1's child-process stream redirection is unreliable on this host.

param(
    [string]$Name,
    [string]$Executable,
    [string]$File,
    [string]$Args,
    [switch]$AsAdmin,
    [switch]$Silent,
    [string]$WindowStyle,
    [switch]$Wait
)

# Silent (hide console black window, run in background) is ON by default.
# Only -Silent:$false turns it off.
if (-not $PSBoundParameters.ContainsKey('Silent')) { $Silent = $true }

# Remove case-variant duplicate env vars (e.g. Path vs PATH, http_proxy vs HTTP_PROXY) from the
# current process. Start-Process copies the environment into a case-insensitive dictionary on
# launch, which throws "duplicate key" when such dupes exist.
$lowerSeen = @{}
foreach ($kv in [System.Environment]::GetEnvironmentVariables().GetEnumerator()) {
    $lk = $kv.Key.ToLower()
    if ($lowerSeen.ContainsKey($lk)) {
        Remove-Item -Path "Env:$($kv.Key)" -ErrorAction SilentlyContinue
    } else {
        $lowerSeen[$lk] = $true
    }
}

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

# Detect whether the target exe is a console-subsystem (CUI) program.
# Console programs pop a black window unless hidden.
function Test-ConsoleApp([string]$path) {
    try {
        if (-not (Test-Path $path)) { return $false }
        $bytes = [System.IO.File]::ReadAllBytes($path)
        if ($bytes.Length -lt 0x40 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) { return $false } # MZ
        $e_lfanew = [BitConverter]::ToInt32($bytes, 0x3C)
        $opt = $e_lfanew + 24
        $magic = [BitConverter]::ToUInt16($bytes, $opt)   # 0x10B=PE32, 0x20B=PE32+
        $subsys = [BitConverter]::ToUInt16($bytes, $opt + 0x44)
        return ($subsys -eq 3)  # IMAGE_SUBSYSTEM_WINDOWS_CUI
    } catch { return $false }
}

if (-not $Executable) { $Executable = Resolve-Exe $Name }

if ($Executable) { $Executable = $Executable.Trim() }
if ($File) { $File = $File.Trim() }

# Validate: at least one clear launch target
if (-not $Executable -and -not $File) {
    [pscustomobject]@{ Ok = $false; Error = "No launch target: confirm -Name matches an installed app or pass -Executable, or use -File for a file/URL" } | ConvertTo-Json -Compress
    exit 1
}

$isConsole = $false
if ($Executable -and (Test-Path $Executable)) { $isConsole = Test-ConsoleApp $Executable }

# hidden = silently hide the console black window (only for console programs; GUI stays visible)
$hidden = ($Silent -and $isConsole -and -not $AsAdmin)

try {
    $startArgs = @{ PassThru = $true }
    if ($AsAdmin) { $startArgs['Verb'] = 'RunAs' }
    if ($Wait) { $startArgs['Wait'] = $true }

    if ($WindowStyle) {
        $startArgs['WindowStyle'] = $WindowStyle
    } elseif ($hidden) {
        $startArgs['WindowStyle'] = 'Hidden'
    } else {
        $startArgs['WindowStyle'] = 'Normal'
    }

    if ($File) {
        if ($Executable) {
            $startArgs['FilePath'] = $Executable
            $startArgs['ArgumentList'] = if ($Args) { @($Args, $File) } else { @($File) }
        } else {
            $startArgs['FilePath'] = $File
        }
    } else {
        $startArgs['FilePath'] = $Executable
        if ($Args) { $startArgs['ArgumentList'] = $Args }
    }

    $proc = Start-Process @startArgs
    $pidVal = if ($proc) { $proc.Id } else { $null }
    $exitCode = if ($Wait -and $proc) { $proc.ExitCode } else { $null }

    [pscustomobject]@{
        Ok         = $true
        Executable = $Executable
        File       = $File
        Args       = $Args
        AsAdmin    = [bool]$AsAdmin
        Silent     = [bool]$Silent
        IsConsole  = $isConsole
        Pid        = $pidVal
        ExitCode   = $exitCode
        Note       = "Launched (background unless -Wait). Silent=$Silent -> console black window hidden when applicable; GUI window stays visible. Use -Wait to block until exit."
    } | ConvertTo-Json -Compress
} catch {
    [pscustomobject]@{ Ok = $false; Error = $_.Exception.Message } | ConvertTo-Json -Compress
    exit 1
}
