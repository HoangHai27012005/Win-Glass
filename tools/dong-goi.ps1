# Đóng gói bản release Pilune thành một file cài đặt duy nhất: dong-goi\Pilune-Setup.exe
# Cách dùng: powershell -File tools\dong-goi.ps1
$ErrorActionPreference = 'Stop'

$goc = Split-Path $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $goc 'target' }

Push-Location $goc
$oldExe = $env:PILUNE_EXE
$oldClean = $env:PILUNE_CLEAN_EXE
try {
    Write-Host '1/2 Dựng bản release pilune và pilune-clean...'
    cargo build --release -j 3 -p pilune -p pilune-clean
    if ($LASTEXITCODE -ne 0) {
        throw "Dựng pilune / pilune-clean thất bại (mã $LASTEXITCODE)"
    }

    $piluneExe = Join-Path $target 'release\pilune.exe'
    $cleanExe = Join-Path $target 'release\pilune-clean.exe'
    if (-not (Test-Path $piluneExe)) { throw "Không thấy $piluneExe" }
    if (-not (Test-Path $cleanExe)) { throw "Không thấy $cleanExe" }

    $env:PILUNE_EXE = $piluneExe
    $env:PILUNE_CLEAN_EXE = $cleanExe

    Write-Host '2/2 Dựng pilune-setup...'
    cargo build --release -j 3 -p pilune-setup
    if ($LASTEXITCODE -ne 0) {
        throw "Dựng pilune-setup thất bại (mã $LASTEXITCODE)"
    }

    $setupExe = Join-Path $target 'release\pilune-setup.exe'
    if (-not (Test-Path $setupExe)) { throw "Không thấy $setupExe" }

    $outDir = Join-Path $goc 'dong-goi'
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $out = Join-Path $outDir 'Pilune-Setup.exe'
    Copy-Item -Force $setupExe $out

    $info = Get-Item $out
    $mb = [Math]::Round($info.Length / 1MB, 2)
    $sha = (Get-FileHash -Path $out -Algorithm SHA256).Hash

    Write-Host ''
    Write-Host "File:    $out"
    Write-Host "Cỡ file: $mb MB ($($info.Length) byte)"
    Write-Host "SHA-256: $sha"
} finally {
    if ($null -eq $oldExe) { Remove-Item Env:PILUNE_EXE -ErrorAction SilentlyContinue } else { $env:PILUNE_EXE = $oldExe }
    if ($null -eq $oldClean) { Remove-Item Env:PILUNE_CLEAN_EXE -ErrorAction SilentlyContinue } else { $env:PILUNE_CLEAN_EXE = $oldClean }
    Pop-Location
}
