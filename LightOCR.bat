@echo off
setlocal enabledelayedexpansion

title LightOCR - Local OCR
color 0F

echo ==================================================
echo   LightOCR
echo   Local OCR -- PDF and images to Markdown
echo ==================================================
echo.

:: ── Check Python ───────────────────────────────────
where python >nul 2>&1
if %errorlevel% neq 0 (
    where python3 >nul 2>&1
    if %errorlevel% neq 0 (
        echo [ERROR] Python not found.
        echo         Install Python 3.10+ from https://www.python.org/downloads/
        echo         Make sure to check "Add Python to PATH" during installation.
        echo.
        pause
        exit /b 1
    )
    set "PY=python3"
) else (
    set "PY=python"
)

:: Verify version >= 3.10
for /f "tokens=*" %%v in ('%PY% -c "import sys; print(f'{sys.version_info.major}.{sys.version_info.minor}')"') do set "PYVER=%%v"
for /f "tokens=1,2 delims=." %%a in ("%PYVER%") do (
    if %%a lss 3 (
        echo [ERROR] Python 3.10+ required, found %PYVER%
        pause
        exit /b 1
    )
    if %%a equ 3 if %%b lss 10 (
        echo [ERROR] Python 3.10+ required, found %PYVER%
        pause
        exit /b 1
    )
)
echo [OK]    Python %PYVER% detected

:: ── Navigate to project root ───────────────────────
cd /d "%~dp0"

:: ── Install backend dependencies ───────────────────
if exist "backend\requirements.txt" (
    echo [INFO]  Installing backend dependencies ...
    %PY% -m pip install -q -r backend\requirements.txt
    if %errorlevel% neq 0 (
        echo [ERROR] Failed to install dependencies
        pause
        exit /b 1
    )
    echo [OK]    Dependencies installed
) else (
    echo [WARN]  backend\requirements.txt not found
)

:: ── Build frontend if needed ───────────────────────
if not exist "frontend\dist\index.html" (
    where node >nul 2>&1
    if %errorlevel% equ 0 (
        if exist "frontend\package.json" (
            if not exist "frontend\node_modules" (
                echo [INFO]  Installing frontend dependencies ...
                cd frontend
                call npm install
                cd ..
            )
            echo [INFO]  Building frontend ...
            cd frontend
            call npm run build
            cd ..
            if exist "frontend\dist\index.html" (
                echo [OK]    Frontend built
            ) else (
                echo [WARN]  Frontend build failed, continuing without web UI
            )
        )
    ) else (
        echo [WARN]  Node.js not found -- skipping frontend build
        echo         Install Node.js 18+ from https://nodejs.org if you want the web UI
    )
) else (
    echo [OK]    Frontend already built
)

:: ── Start server ───────────────────────────────────
echo.
echo [OK]    Starting LightOCR at http://localhost:8000
echo         Press Ctrl+C to stop.
echo.

:: Open browser after 2 seconds
start "" /b cmd /c "timeout /t 2 /nobreak >nul && start http://localhost:8000"

:: Start uvicorn
%PY% -m uvicorn backend.app.main:app --host 0.0.0.0 --port 8000

echo.
echo [INFO]  LightOCR stopped.
pause
