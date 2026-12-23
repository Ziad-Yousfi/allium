@echo off
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust est absent. Installe-le avec : winget install Rustlang.Rustup
  pause
  exit /b 1
)
rem Executable autonome : aucun Visual C++ Redistributable a installer.
set "RUSTFLAGS=-C target-feature=+crt-static"
cargo build --release
if errorlevel 1 goto erreur
if not exist dist mkdir dist
copy /y target\release\Allium.exe dist\ >nul
if errorlevel 1 goto erreur
copy /y target\release\allium-chat.exe dist\ >nul
if errorlevel 1 goto erreur
echo.
echo Termine : dist\Allium.exe
if not "%~1"=="nopause" pause
exit /b 0

:erreur
echo.
echo La compilation a echoue. Ferme Allium s'il est ouvert, puis recommence.
if not "%~1"=="nopause" pause
exit /b 1
