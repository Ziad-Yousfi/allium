@echo off
cd /d "%~dp0"
echo [1/2] Application...
call build.bat nopause
if errorlevel 1 goto erreur

echo [2/2] Installateur...
set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" goto pasdoutil
"%ISCC%" installer\Allium.iss
if errorlevel 1 goto erreur
echo.
echo Termine : installer\output
pause
exit /b 0

:pasdoutil
echo Inno Setup est absent.
echo Installe-le avec : winget install JRSoftware.InnoSetup
pause
exit /b 1

:erreur
echo La compilation a echoue.
pause
exit /b 1
