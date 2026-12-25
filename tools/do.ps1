# Đo RAM và CPU của bản release khi không thao tác. Không ẩn taskbar, không nhận phím.
# Cách dùng: powershell -File tools\do.ps1 [-Giay 20]
param([int]$Giay = 20)
$ErrorActionPreference = 'Stop'
$goc = Split-Path $PSScriptRoot
$exe = Join-Path $goc 'target\release\pilune.exe'
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Do {
  [StructLayout(LayoutKind.Sequential)] struct LII { public uint size, time; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII i);
  public static uint Cham() { var i = new LII { size = 8 }; GetLastInputInfo(ref i); return i.time; }
}
'@
function Cpu([int]$id) { (Get-Process -Id $id).TotalProcessorTime.TotalMilliseconds }
function DwmCpu {
    # dwm chạy bằng tài khoản khác nên Get-Process không đọc được giờ CPU.
    $t = 0
    Get-CimInstance Win32_Process -Filter "Name='dwm.exe'" | ForEach-Object { $t += ($_.KernelModeTime + $_.UserModeTime) / 10000 }
    $t
}
$nhan = [Environment]::ProcessorCount
function Do-Luot($id) {
    $c0 = $(if ($id) { Cpu $id } else { 0 }); $d0 = DwmCpu; $cham = [Do]::Cham()
    $sw = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep -Seconds $Giay
    $c1 = $(if ($id) { Cpu $id } else { 0 }); $d1 = DwmCpu; $ms = $sw.ElapsedMilliseconds
    [pscustomobject]@{
        pilune = [Math]::Round(($c1 - $c0) / $ms / $nhan * 100, 3)
        dwm    = [Math]::Round(($d1 - $d0) / $ms / $nhan * 100, 3)
        sach   = ([Do]::Cham() -eq $cham)
    }
}
$truoc = Do-Luot $null
$p = Start-Process $exe -ArgumentList '--bar', '--khong-an-taskbar' -PassThru
try {
    Start-Sleep -Seconds 6
    $sau = Do-Luot $p.Id
    $m = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)"
    $con = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($p.Id)").Count
    $commit = (Get-CimInstance Win32_Process -Filter "ProcessId=$($p.Id)").PageFileUsage / 1024
    [pscustomobject]@{
        ngay        = (Get-Date -Format 'yyyy-MM-dd HH:mm')
        commit_git  = (git -C $goc rev-parse --short HEAD)
        ram_rieng   = [Math]::Round($m.WorkingSetPrivate / 1MB, 1)
        commit_mb   = [Math]::Round($commit, 1)
        cpu_pilune  = $sau.pilune
        dwm_them    = [Math]::Round($sau.dwm - $truoc.dwm, 3)
        tien_trinh_con = $con
        khong_ai_cham  = ($truoc.sach -and $sau.sach)
    } | Format-List
} finally { if (!$p.HasExited) { $p.Kill() } }
