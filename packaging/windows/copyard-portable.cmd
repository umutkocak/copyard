@echo off
rem Starts Copyard with its clips and settings in the folder "data" next to this file.
set "COPYARD_DATA_DIR=%~dp0data"
if not exist "%COPYARD_DATA_DIR%" mkdir "%COPYARD_DATA_DIR%"
start "" "%~dp0copyard.exe"
