param([string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist'),
      [ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version = '0.1.0')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    cargo build --locked --workspace --release
    if ($LASTEXITCODE) { throw 'Cargo release build failed' }
    $desktop = Join-Path $OutputDirectory 'desktop'
    $plugin = Join-Path $OutputDirectory 'obs'
    $bin = Join-Path $plugin 'obs-plugins\64bit'
    $data = Join-Path $plugin 'data\obs-plugins\reyna-overlay'
    New-Item -ItemType Directory -Force $desktop,$bin,$data | Out-Null
    Copy-Item 'target\release\reyna-overlay.exe' $desktop -Force
    Copy-Item 'target\release\reyna_obs_source.dll' (Join-Path $bin 'reyna-overlay.dll') -Force
    foreach ($dest in $desktop,$data) {
        Copy-Item assets $dest -Recurse -Force
        Copy-Item config.default.json $dest -Force
        Copy-Item scripts/update-overlay.ps1 $dest -Force
        Set-Content -LiteralPath (Join-Path $dest version.txt) -Value $Version -Encoding ascii
    }
    Copy-Item README.md $desktop -Force
    Compress-Archive -Path "$desktop\*" -DestinationPath (Join-Path $OutputDirectory 'reyna-desktop.zip') -Force
    Compress-Archive -Path "$plugin\*" -DestinationPath (Join-Path $OutputDirectory 'reyna-obs-plugin.zip') -Force
} finally { Pop-Location }

