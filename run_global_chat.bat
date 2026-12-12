@echo off
setlocal EnableExtensions
title Devil.co AI OS - Global Multi-Agent Chat System

echo =====================================================================
echo         Devil.co AI OS - Global Multi-Agent Chat System (v1)
echo =====================================================================
echo.

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
set "BACKEND_SCRIPT=%ROOT%\backend\run_backend.py"
set "BACKEND_LOG_DIR=%ROOT%\backend\data\logs"
set "LAUNCH_ID=%RANDOM%-%RANDOM%"
set "GLOBAL_CHAT_READY_FILE=%BACKEND_LOG_DIR%\ready-%LAUNCH_ID%.port"
set "BACKEND_LOG=%BACKEND_LOG_DIR%\backend-%LAUNCH_ID%.log"
set "BACKEND_LOG_ERR=%BACKEND_LOG_DIR%\backend-%LAUNCH_ID%.err.log"
set "FRONTEND_EXE=%ROOT%\frontend\target\release\global-chat-frontend.exe"
set "FRONTEND_DIR=%ROOT%\frontend"

rem A release built while Common was open can be installed after it closes.
if exist "%FRONTEND_EXE%.pending" (
    move /Y "%FRONTEND_EXE%.pending" "%FRONTEND_EXE%" >nul
    if errorlevel 1 (
        echo [ERROR] Close the running Common desktop and start this launcher again to apply its update.
        exit /b 1
    )
)

where cargo >nul 2>&1
if errorlevel 1 if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where cargo >nul 2>&1
if errorlevel 1 (
    if not exist "%FRONTEND_EXE%" (
        echo [ERROR] cargo not found and "%FRONTEND_EXE%" does not exist.
        exit /b 1
    )
    goto :after_frontend_build
)

where cl >nul 2>&1
if not errorlevel 1 goto :run_cargo_build
if exist "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
    call "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
    goto :run_cargo_build
)
if exist "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
    call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
    goto :run_cargo_build
)
if exist "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" (
    call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" >nul
)

:run_cargo_build
echo [0/2] Building latest Rust GPUI Frontend...
pushd "%FRONTEND_DIR%"
cargo build --release --bin global-chat-frontend
set "BUILD_EXIT=%ERRORLEVEL%"
popd
if not "%BUILD_EXIT%"=="0" (
    echo [ERROR] Frontend build failed with code %BUILD_EXIT%.
    exit /b %BUILD_EXIT%
)

:after_frontend_build

if not exist "%BACKEND_LOG_DIR%" mkdir "%BACKEND_LOG_DIR%" >nul 2>&1
if not defined RUST_BACKTRACE set "RUST_BACKTRACE=1"

if not exist "%BACKEND_SCRIPT%" (
    echo [ERROR] Backend entrypoint not found: "%BACKEND_SCRIPT%"
    exit /b 1
)

set "PS_EXE=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
if not exist "%PS_EXE%" set "PS_EXE=powershell.exe"
set "TASKKILL_EXE=%SystemRoot%\System32\taskkill.exe"
if not exist "%TASKKILL_EXE%" set "TASKKILL_EXE=taskkill.exe"

set "PY_EXE="
if exist "%ROOT%\.venv\Scripts\python.exe" set "PY_EXE=%ROOT%\.venv\Scripts\python.exe"
if not defined PY_EXE for /f "usebackq delims=" %%E in (`py -3.10 -c "import sys; print(sys.executable)" 2^>nul`) do if not defined PY_EXE set "PY_EXE=%%E"
if not defined PY_EXE for /f "usebackq delims=" %%E in (`py -3 -c "import sys; print(sys.executable)" 2^>nul`) do if not defined PY_EXE set "PY_EXE=%%E"
if not defined PY_EXE for /f "usebackq delims=" %%E in (`python -c "import sys; print(sys.executable)" 2^>nul`) do if not defined PY_EXE set "PY_EXE=%%E"
if not defined PY_EXE goto :no_python

for /f "usebackq delims=" %%T in (`call "%PY_EXE%" -c "import secrets; print(secrets.token_urlsafe(32))"`) do set "GLOBAL_CHAT_SESSION_TOKEN=%%T"
if not defined GLOBAL_CHAT_SESSION_TOKEN exit /b 1

set "TARGET_HTTP_PORT=8765"
if defined COMMON_HTTP_PORT set "TARGET_HTTP_PORT=%COMMON_HTTP_PORT%"
"%PS_EXE%" -NoProfile -ExecutionPolicy Bypass -Command "if (-not (Get-Process -Name 'global-chat-frontend' -ErrorAction SilentlyContinue)) { $conns = Get-NetTCPConnection -LocalPort ([int]$env:TARGET_HTTP_PORT) -State Listen -ErrorAction SilentlyContinue; foreach ($c in $conns) { $p = Get-CimInstance Win32_Process -Filter ('ProcessId=' + $c.OwningProcess) -ErrorAction SilentlyContinue; if ($p -and $p.CommandLine -like '*run_backend.py*') { Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue; if ($p.ParentProcessId) { $par = Get-CimInstance Win32_Process -Filter ('ProcessId=' + $p.ParentProcessId) -ErrorAction SilentlyContinue; if ($par -and $par.CommandLine -like '*run_backend.py*') { Stop-Process -Id $par.ProcessId -Force -ErrorAction SilentlyContinue } } } } }" >nul 2>&1

echo [1/2] Launching Python gRPC Backend on an available loopback port...
set "BACKEND_PID_FILE=%BACKEND_LOG_DIR%\backend-%LAUNCH_ID%.pid"
if exist "%BACKEND_PID_FILE%" del /q "%BACKEND_PID_FILE%" >nul 2>&1
"%PS_EXE%" -NoProfile -ExecutionPolicy Bypass -Command "$proc = Start-Process -FilePath $env:PY_EXE -ArgumentList @('-u', 'run_backend.py', '0') -WorkingDirectory (Split-Path $env:BACKEND_SCRIPT -Parent) -RedirectStandardOutput $env:BACKEND_LOG -RedirectStandardError $env:BACKEND_LOG_ERR -WindowStyle Hidden -PassThru; [System.IO.File]::WriteAllText($env:BACKEND_PID_FILE, [string]$proc.Id)"
set "BACKEND_PID="
if exist "%BACKEND_PID_FILE%" set /p BACKEND_PID=<"%BACKEND_PID_FILE%"

if not defined BACKEND_PID goto :backend_spawn_failed

echo     Backend PID=%BACKEND_PID%. Waiting for its assigned port...
"%PS_EXE%" -NoProfile -ExecutionPolicy Bypass -Command "$backendPid = [int]$env:BACKEND_PID; $deadline = (Get-Date).AddSeconds(25); while ((Get-Date) -lt $deadline) { if (-not (Get-Process -Id $backendPid -ErrorAction SilentlyContinue)) { Write-Error 'Backend exited before becoming ready.'; exit 2 }; if (Test-Path -LiteralPath $env:GLOBAL_CHAT_READY_FILE) { exit 0 }; Start-Sleep -Milliseconds 100 }; Write-Error 'Timed out waiting for backend readiness.'; exit 3"
if errorlevel 1 goto :backend_health_failed

set "GLOBAL_CHAT_PORT="
if exist "%GLOBAL_CHAT_READY_FILE%" set /p GLOBAL_CHAT_PORT=<"%GLOBAL_CHAT_READY_FILE%"
if not defined GLOBAL_CHAT_PORT goto :backend_health_failed
set "GLOBAL_CHAT_HTTP_PORT="
if exist "%GLOBAL_CHAT_READY_FILE%.http" set /p GLOBAL_CHAT_HTTP_PORT=<"%GLOBAL_CHAT_READY_FILE%.http"
"%PY_EXE%" "%ROOT%\backend\check_ready.py"
if errorlevel 1 goto :backend_health_failed

echo     Authenticated backend online on 127.0.0.1:%GLOBAL_CHAT_PORT% [PID=%BACKEND_PID%].
echo [2/2] Launching Rust GPUI Frontend [RUST_BACKTRACE=%RUST_BACKTRACE%]...
set "FRONTEND_EXIT=0"
if exist "%FRONTEND_EXE%" goto :run_release_exe

pushd "%FRONTEND_DIR%"
cargo run --release --bin global-chat-frontend
set "FRONTEND_EXIT=%ERRORLEVEL%"
popd
goto :cleanup

:run_release_exe
"%FRONTEND_EXE%"
set "FRONTEND_EXIT=%ERRORLEVEL%"

:cleanup
echo [Cleanup] Stopping backend process PID=%BACKEND_PID%...
"%TASKKILL_EXE%" /PID %BACKEND_PID% /T /F >nul 2>&1
if not "%FRONTEND_EXIT%"=="0" echo [ERROR] Frontend exited with code %FRONTEND_EXIT%.
exit /b %FRONTEND_EXIT%

:no_python
echo [ERROR] Python 3.10+ interpreter not found [checked py -3.10, py -3, python].
exit /b 1

:backend_spawn_failed
echo [ERROR] Failed to start Python backend process using "%PY_EXE%".
if exist "%BACKEND_LOG%" type "%BACKEND_LOG%"
if exist "%BACKEND_LOG_ERR%" type "%BACKEND_LOG_ERR%"
exit /b 1

:backend_health_failed
echo [ERROR] Backend failed health/readiness check. Recent backend logs:
if exist "%BACKEND_LOG%" type "%BACKEND_LOG%"
if exist "%BACKEND_LOG_ERR%" type "%BACKEND_LOG_ERR%"
"%TASKKILL_EXE%" /PID %BACKEND_PID% /T /F >nul 2>&1
exit /b 1
