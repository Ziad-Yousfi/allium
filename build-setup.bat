@echo off
cd /d "%~dp0"
echo [1/3] Interface web...
call npm run build
if errorlevel 1 goto erreur

echo [2/3] Application autonome (sans .NET a installer)...
if exist "installer\payload" rmdir /s /q "installer\payload"
call dotnet publish desktop\Allium.csproj -c Release -r win-x64 --self-contained true -o installer\payload
if errorlevel 1 goto erreur

echo [3/3] Installateur...
set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" goto pasdoutil
"%ISCC%" installer\Allium.iss
if errorlevel 1 goto erreur

echo.
echo Termine : installer\output\Allium-Setup-1.0.0.exe
pause
exit /b 0

:pasdoutil
echo.
echo Inno Setup est absent.
echo Installe-le avec : winget install JRSoftware.InnoSetup
pause
exit /b 1

:erreur
echo.
echo La compilation a echoue.
pause
exit /b 1
