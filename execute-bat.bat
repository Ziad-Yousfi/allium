@echo off
cd /d "%~dp0"
rem Lance l'application Allium (.NET + WebView2)
if not exist "desktop\publish\Allium.exe" (
  echo Premiere compilation, merci de patienter...
  call build-app.bat
)
start "" "desktop\publish\Allium.exe"
