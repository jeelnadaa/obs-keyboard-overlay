param([string]$ObsDirectory = "$env:ProgramFiles\obs-studio")
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath (Join-Path $ObsDirectory 'bin\64bit\obs.dll'))) { throw "OBS x64 was not found in $ObsDirectory" }
if (Get-Process obs64 -ErrorAction SilentlyContinue) { throw 'Close OBS Studio before installing the DLL.' }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
& (Join-Path $PSScriptRoot 'package-release.ps1')
Copy-Item (Join-Path $root 'dist\obs\*') $ObsDirectory -Recurse -Force
Write-Output 'Installed. In OBS Sources, choose + and then Chibi Reyna Overlay.'

