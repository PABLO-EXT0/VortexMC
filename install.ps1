# VortexMC installer for Windows. Downloads the latest release's installer, checks it and runs it.
# VortexMC needs no extra libraries on Windows, and it downloads Java itself.
#
#   irm https://raw.githubusercontent.com/PABLO-EXT0/VortexMC-releases/main/install.ps1 | iex
#
# Linux has its own script: https://raw.githubusercontent.com/PABLO-EXT0/VortexMC-releases/main/install.sh

# Everything runs in its own block, so piping into iex leaves the PowerShell window's settings alone.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # Windows PowerShell downloads far slower while drawing its progress bar
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'VortexMC needs 64-bit Windows.' }

    $repo = 'PABLO-EXT0/VortexMC-releases'
    Write-Host '==> Finding the latest release...'
    $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'VortexMC-installer' }
    $asset = $release.assets | Where-Object { $_.name -like '*-setup.exe' } | Select-Object -First 1
    if (-not $asset) { throw "No installer found in the latest release of $repo." }
    if ($asset.digest -notlike 'sha256:*') { throw "The latest release has no sha256 checksum for $($asset.name), so the download can't be verified." }

    $dir = Join-Path ([IO.Path]::GetTempPath()) ('vortexmc-' + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $dir | Out-Null
    try {
        $file = Join-Path $dir $asset.name
        Write-Host "==> Downloading $($asset.name)..."
        Invoke-WebRequest $asset.browser_download_url -OutFile $file -UseBasicParsing

        # GitHub publishes each file's checksum as "sha256:<hex>". Fail closed without it (as install.sh does).
        $got = (Get-FileHash $file -Algorithm SHA256).Hash
        if ($got -ne $asset.digest.Substring(7)) { throw 'The download does not match its checksum. Try again.' }

        Write-Host '==> Starting the installer...'
        $setup = Start-Process $file -Wait -PassThru
        if ($setup.ExitCode -ne 0) { throw "The installer did not finish (exit code $($setup.ExitCode))." }
        Write-Host '==> VortexMC is installed. Open it from the Start menu.'
    }
    finally {
        Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
