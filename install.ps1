$ErrorActionPreference = 'Stop'

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = 'liwidale/lifetch'
$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\lifetch'
$TempDir = Join-Path ([IO.Path]::GetTempPath()) ("lifetch-install-" + [Guid]::NewGuid().ToString('N'))

try {
    Write-Host 'Fetching latest LiFetch release metadata...'
    $headers = @{ 'User-Agent' = 'lifetch-installer' }
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $headers
    $tag = $release.tag_name

    $zipAsset = $release.assets | Where-Object { $_.name -like 'lifetch-*-windows-x86_64.zip' } | Select-Object -First 1
    if (-not $zipAsset) {
        throw "No Windows x86_64 archive found in release $tag."
    }

    $checksumAsset = $release.assets | Where-Object { $_.name -eq 'checksums.txt' } | Select-Object -First 1

    New-Item -ItemType Directory -Path $TempDir -Force | Out-Null
    $zipPath = Join-Path $TempDir $zipAsset.name

    Write-Host "Downloading $($zipAsset.name)..."
    Invoke-WebRequest -Uri $zipAsset.browser_download_url -OutFile $zipPath -UseBasicParsing

    if ($checksumAsset) {
        $checksumPath = Join-Path $TempDir 'checksums.txt'
        Invoke-WebRequest -Uri $checksumAsset.browser_download_url -OutFile $checksumPath -UseBasicParsing
        $expectedLine = Get-Content $checksumPath | Where-Object { $_ -match [Regex]::Escape($zipAsset.name) } | Select-Object -First 1
        if ($expectedLine) {
            $expectedHash = ($expectedLine -split '\s+')[0].Trim().ToLowerInvariant()
            $actualHash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($expectedHash -ne $actualHash) {
                throw "Checksum verification failed for $($zipAsset.name)."
            }
            Write-Host 'SHA-256 checksum verified.'
        }
    }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $extractDir = Join-Path $TempDir 'extract'
    Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force

    $exeSource = Join-Path $extractDir 'lifetch.exe'
    if (-not (Test-Path $exeSource)) {
        throw 'lifetch.exe was not found inside the release archive.'
    }

    $exeDest = Join-Path $InstallDir 'lifetch.exe'
    Copy-Item -Path $exeSource -Destination $exeDest -Force

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $userPath) { $userPath = '' }
    $entries = $userPath -split ';' | Where-Object { $_.Trim() -ne '' }
    $normalizedTarget = $InstallDir.TrimEnd('\').ToLowerInvariant()
    $alreadyInPath = $entries | Where-Object { $_.TrimEnd('\').ToLowerInvariant() -eq $normalizedTarget }

    if (-not $alreadyInPath) {
        $newUserPath = ($entries + $InstallDir) -join ';'
        [Environment]::SetEnvironmentVariable('Path', $newUserPath, 'User')
        Write-Host "Added $InstallDir to your user PATH."
    }

    $sessionEntries = $env:Path -split ';' | Where-Object { $_.Trim() -ne '' }
    $inSession = $sessionEntries | Where-Object { $_.TrimEnd('\').ToLowerInvariant() -eq $normalizedTarget }
    if (-not $inSession) {
        $env:Path = "$InstallDir;$env:Path"
    }

    Write-Host "Installed LiFetch $tag to $exeDest."
    $resolved = Get-Command lifetch -ErrorAction SilentlyContinue
    if ($resolved -and $resolved.Source -and ($resolved.Source.ToLowerInvariant() -ne $exeDest.ToLowerInvariant())) {
        Write-Host "warning: another lifetch binary at '$($resolved.Source)' appears earlier in PATH — remove it so the installed copy runs."
    }
    Write-Host "Run 'lifetch' to start, or 'lifetch ui' to open the configurator."
} finally {
    if (Test-Path $TempDir) {
        Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
