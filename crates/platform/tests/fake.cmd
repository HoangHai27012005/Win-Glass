@echo off
if "%1"=="server" (
 powershell.exe -NoProfile -NonInteractive -Command "$null=[Console]::ReadLine(); '{\"id\":1,\"result\":{}}'; $null=[Console]::ReadLine(); $null=[Console]::ReadLine(); '{\"id\":2,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":17}}}}'; Start-Sleep -Seconds 60"
 exit /b
)
if "%1"=="flood" (
 powershell.exe -NoProfile -NonInteractive -Command "[Console]::OpenStandardOutput().Write((New-Object byte[] 52428800),0,52428800)"
 exit /b
)
if "%1"=="hang" (
 powershell.exe -NoProfile -NonInteractive -Command "$f=[IO.File]::Create('alive'); Start-Sleep -Seconds 60; $f.Close()"
 exit /b
)
echo bad
