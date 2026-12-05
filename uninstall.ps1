$ErrorActionPreference = 'Stop'

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\lifetch'
$normalizedTarget = $InstallDir.TrimEnd('\').ToLowerInvariant()

if (Test-Path $InstallDir) {
    Remove-Item -Path $InstallDir -Recurse -Force
    Write-Host "Removed $InstallDir."
} else {
    Write-Host "Install directory not found at $InstallDir."
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if ($userPath) {
    $entries = $userPath -split ';' | Where-Object {
        $_.Trim() -ne '' -and $_.TrimEnd('\').ToLowerInvariant() -ne $normalizedTarget
    }
    [Environment]::SetEnvironmentVariable('Path', ($entries -join ';'), 'User')
    Write-Host 'Removed lifetch from your user PATH.'
}

Write-Host 'LiFetch uninstalled. User config at ~/.config/lifetch was preserved.'
