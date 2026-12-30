@echo off
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0duckyprobe.ps1" stop & exit /b
