@echo off
setlocal
set "PY=%~dp0.torrent-env\Scripts\python.exe"
if exist "%~dp0components\torrent\python.exe" set "PY=%~dp0components\torrent\python.exe"
if not exist "%PY%" (
 echo Install BitTorrent under Settings - Extensions in Alara first.
 pause
 exit /b 1
)
"%PY%" -I "%~dp0torrent_player.py"
if errorlevel 1 pause
