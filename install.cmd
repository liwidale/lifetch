@echo off
setlocal
set "SRC=%~dp0lifetch.exe"
set "DEST=%LOCALAPPDATA%\Programs\lifetch"

if not exist "%SRC%" (
  echo error: lifetch.exe not found next to install.cmd - extract the full zip archive first
  pause
  exit /b 1
)

if not exist "%DEST%" mkdir "%DEST%"
copy /Y "%SRC%" "%DEST%\lifetch.exe" >nul
if errorlevel 1 (
  echo error: could not copy lifetch.exe to "%DEST%" - close running lifetch instances and retry
  pause
  exit /b 1
)

powershell -NoProfile -ExecutionPolicy Bypass -Command "$d = '%DEST%'; $p = [Environment]::GetEnvironmentVariable('Path','User'); if (-not $p) { $p = '' }; $e = $p -split ';' | Where-Object { $_.Trim() -ne '' }; if (-not ($e | Where-Object { $_.TrimEnd('\').ToLowerInvariant() -eq $d.TrimEnd('\').ToLowerInvariant() })) { [Environment]::SetEnvironmentVariable('Path', (($e + $d) -join ';'), 'User') }"

echo Installed lifetch to %DEST%\lifetch.exe
echo Open a new terminal and run: lifetch
echo.
pause
