@echo off
cd /d "%~dp0"
rem Reconstruit l'interface web puis l'application
echo [1/2] Interface web...
call npm run build
if errorlevel 1 goto erreur

echo [2/2] Application...
call dotnet publish desktop\Allium.csproj -c Release -r win-x64 --self-contained false -o desktop\publish
if errorlevel 1 goto erreur

echo.
echo Termine : desktop\publish\Allium.exe
pause
exit /b 0

:erreur
echo.
echo La compilation a echoue.
pause
exit /b 1
