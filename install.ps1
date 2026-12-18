# Drift Buddy installer for Windows.
# Downloads the prebuilt release (nothing to build) and runs `drift setup`.
#   irm https://raw.githubusercontent.com/omerAJ/drift-buddy/main/install.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes downloads crawl on Windows PowerShell
    if (-not [Environment]::Is64BitOperatingSystem) {
        Write-Host "Sorry, Drift Buddy needs 64-bit Windows."
        return
    }
    $file = 'drift-buddy-windows-x64.tar.gz'
    $url = "https://github.com/omerAJ/drift-buddy/releases/latest/download/$file"
    $dir = Join-Path ([IO.Path]::GetTempPath()) ('drift-buddy-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $dir | Out-Null
    try {
        Write-Host "Downloading Drift Buddy..."
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile (Join-Path $dir $file)
        # Windows' own tar (10 1803 and later), not a Git Bash one that misreads C:\ paths.
        $tar = Join-Path $env:SystemRoot 'System32\tar.exe'
        if (-not (Test-Path $tar)) { $tar = 'tar' }
        & $tar -xzf (Join-Path $dir $file) -C $dir
        if ($LASTEXITCODE -ne 0) { throw "Couldn't unpack the download." }
        & (Join-Path $dir 'drift.exe') setup @args
    } finally {
        Start-Sleep -Milliseconds 300
        Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
    }
} @args
