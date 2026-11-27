param([int]$HostProcessId, [switch]$CheckOnly)
$ErrorActionPreference = 'Stop'

function Install-OverlayFiles($Stage, $Destination, $Backup) {
    $applied = [Collections.Generic.List[string]]::new()
    try {
        # Commit the version marker only after every payload file is in place.
        $files = Get-ChildItem -LiteralPath $Stage -File -Recurse |
            Sort-Object { $_.Name -eq 'version.txt' }
        foreach ($file in $files) {
            $relative = $file.FullName.Substring($Stage.Length + 1)
            $target = Join-Path $Destination $relative
            $old = Join-Path $Backup $relative
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
            if ([IO.File]::Exists($target)) {
                [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($old)) | Out-Null
                [IO.File]::Replace($file.FullName, $target, $old)
            } else {
                [IO.File]::Move($file.FullName, $target)
            }
            $applied.Add($relative)
        }
    } catch {
        $failure = $_
        $applied.Reverse()
        foreach ($relative in $applied) {
            $target = Join-Path $Destination $relative
            $old = Join-Path $Backup $relative
            if ([IO.File]::Exists($old)) {
                [IO.File]::Copy($old, $target, $true)
            } else {
                [IO.File]::Delete($target)
            }
        }
        throw $failure
    }
}

function Update-Overlay {
    $repo = 'jeelnadaa/obs-keyboard-overlay'
    $installed = [version](Get-Content -LiteralPath (Join-Path $PSScriptRoot version.txt) -Raw).Trim()
    if (Test-Path -LiteralPath (Join-Path $PSScriptRoot reyna-overlay.exe)) {
        $destination = $PSScriptRoot
        $package = 'desktop'
        $marker = 'version.txt'
        $binary = 'reyna-overlay.exe'
        $hostName = 'the desktop overlay'
    } else {
        $destination = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
        $package = 'obs-plugin'
        $marker = 'data/obs-plugins/reyna-overlay/version.txt'
        $binary = 'obs-plugins/64bit/reyna-overlay.dll'
        $hostName = 'OBS Studio'
        if (!(Test-Path -LiteralPath (Join-Path $destination $binary))) { throw 'The installed OBS plugin could not be located.' }
    }
    $headers = @{ 'User-Agent' = 'Chibi-Agent-Overlay-Updater'; Accept = 'application/vnd.github+json' }
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers $headers -TimeoutSec 30
    if ($release.tag_name -notmatch '^v(\d+\.\d+\.\d+)$' -or $release.draft -or $release.prerelease) { throw 'Invalid stable release metadata.' }
    $latest = [version]$release.tag_name.Substring(1)
    $name = "reyna-$package.zip"
    $asset = @($release.assets | Where-Object name -eq $name)
    if ($asset.Count -ne 1 -or $asset[0].digest -notmatch '^sha256:[a-fA-F0-9]{64}$') { throw "Missing verified release asset $name." }
    if ($CheckOnly) { return "$package installed=$installed latest=$latest asset=$name" }
    Add-Type -AssemblyName System.Windows.Forms
    if ($latest -le $installed) {
        [Windows.Forms.MessageBox]::Show("Your $package is up to date (v$installed).", 'Overlay update') | Out-Null
        return
    }
    if ([Windows.Forms.MessageBox]::Show("Update $package from v$installed to v$latest?", 'Overlay update', 'YesNo') -ne 'Yes') { return }
    # The helper is loaded from the installed package. Elevate only the installed
    # copy in Program Files, before downloading into an administrator-owned folder.
    $protected = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object {
        $_ -and $destination.StartsWith($_ + '\', [StringComparison]::OrdinalIgnoreCase)
    }
    $principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if ($protected -and !$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        Start-Process -FilePath (Join-Path $PSHOME powershell.exe) -Verb RunAs -WindowStyle Hidden -ArgumentList (
            '-NoProfile -ExecutionPolicy Bypass -File "{0}" -HostProcessId {1}' -f $PSCommandPath, $HostProcessId)
        return
    }
    $lock = [Threading.Mutex]::new($false, "Local\ChibiAgentOverlayUpdate-$package")
    try { $owned = $lock.WaitOne(0) } catch [Threading.AbandonedMutexException] { $owned = $true }
    if (!$owned) { $lock.Dispose(); throw 'An update is already running.' }
    $work = Join-Path $destination ('.overlay-update-' + [guid]::NewGuid().ToString('N'))
    $work = [IO.Path]::GetFullPath($work)
    try {
        [IO.Directory]::CreateDirectory($work) | Out-Null
        $zip = Join-Path $work $name
        $stage = Join-Path $work 'stage'
        $backup = Join-Path $work 'backup'
        $url = "https://github.com/$repo/releases/download/$($release.tag_name)/$name"
        Invoke-WebRequest $url -UseBasicParsing -OutFile $zip -TimeoutSec 180
        if ("sha256:$((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash)" -ine $asset[0].digest) { throw 'Downloaded package failed SHA-256 verification.' }
        Expand-Archive -LiteralPath $zip -DestinationPath $stage
        if (!(Test-Path -LiteralPath (Join-Path $stage $binary)) -or
            (Get-Content -LiteralPath (Join-Path $stage $marker) -Raw).Trim() -ne $latest.ToString()) { throw 'The package does not match the selected release.' }
        $hostProcess = Get-Process -Id $HostProcessId -ErrorAction SilentlyContinue
        if ($hostProcess) {
            if ([Windows.Forms.MessageBox]::Show("The update is ready. Close $hostName normally, then click OK to install.", 'Overlay update', 'OKCancel') -ne 'OK') { return }
            if (!$hostProcess.WaitForExit(30000)) { throw "$hostName is still running. Close it and retry." }
        }
        $installStarted = $true
        Install-OverlayFiles $stage $destination $backup
        $installStarted = $false
        [Windows.Forms.MessageBox]::Show("Installed v$latest. You can now open $hostName.", 'Overlay update') | Out-Null
    } finally {
        # Preserve recovery copies after an installation error.
        if (!$installStarted -and [IO.Path]::GetDirectoryName($work) -eq $destination.TrimEnd('\') -and [IO.Directory]::Exists($work)) {
            [IO.Directory]::Delete($work, $true)
        }
        $lock.ReleaseMutex()
        $lock.Dispose()
    }
}

if ($MyInvocation.InvocationName -ne '.') {
    try { Update-Overlay } catch {
        if ($CheckOnly) { throw }
        Add-Type -AssemblyName System.Windows.Forms
        [Windows.Forms.MessageBox]::Show($_.Exception.Message, 'Overlay update failed') | Out-Null
        exit 1
    }
}
