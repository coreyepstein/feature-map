# Install or update `feature-map` on Windows from public GitHub Releases.
param(
  [string]$Version = $env:FEATURE_MAP_VERSION,
  [string]$Repo = $(if ($env:FEATURE_MAP_REPO) { $env:FEATURE_MAP_REPO } else { "coreyepstein/feature-map" }),
  [string]$InstallDir = $(if ($env:FEATURE_MAP_INSTALL_DIR) { $env:FEATURE_MAP_INSTALL_DIR } else { Join-Path $HOME ".local\bin" })
)

$ErrorActionPreference = "Stop"

$Asset = "feature-map-win32-x64.zip"
if ($Version) {
  $BaseUrl = "https://github.com/$Repo/releases/download/$Version"
} else {
  $BaseUrl = "https://github.com/$Repo/releases/latest/download"
}

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("feature-map-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
  Write-Host "Downloading $Asset from $Repo..."
  $ZipPath = Join-Path $TmpDir $Asset
  $SumPath = Join-Path $TmpDir "SHA256SUMS.txt"
  Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/$Asset" -OutFile $ZipPath
  Invoke-WebRequest -UseBasicParsing -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $SumPath

  $SumLine = Get-Content $SumPath | Where-Object { $_ -match "\s+$([regex]::Escape($Asset))$" } | Select-Object -First 1
  if (-not $SumLine) { throw "$Asset not found in SHA256SUMS.txt" }
  $Expected = ($SumLine -split '\s+')[0].ToLowerInvariant()
  $Actual = (Get-FileHash $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($Expected -ne $Actual) { throw "SHA-256 mismatch for $Asset (expected $Expected, got $Actual)" }

  Expand-Archive -Path $ZipPath -DestinationPath $TmpDir -Force
  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  $Dest = Join-Path $InstallDir "feature-map.exe"
  Move-Item -Path (Join-Path $TmpDir "feature-map.exe") -Destination $Dest -Force

  $VerOut = & $Dest --version
  Write-Host "Installed $VerOut -> $Dest (SHA-256 verified)"
  if (-not ($env:PATH -split ';' | Where-Object { $_ -eq $InstallDir })) {
    Write-Host "Add $InstallDir to your user PATH to run 'feature-map' directly."
  }
} finally {
  Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
