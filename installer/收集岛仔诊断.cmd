@echo off
rem Portable package: the diagnostics script is embedded in jarvis.exe.
start "" "%~dp0jarvis.exe" --collect-diagnostics
