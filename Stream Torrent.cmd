@echo off
setlocal
set "PY=%~dp0.torrent-env\Scripts\python.exe"
if not exist "%PY%" (
 echo Please follow the optional BitTorrent setup in README.md first.
 pause
 exit /b 1
)
"%PY%" -I "%~dp0torrent_player.py"
if errorlevel 1 pause
