@echo off
rem Run from the project folder so .env and data\ are found.
cd /d "%~dp0"
cargo build --release || goto end
target\release\Rinne_rust.exe
:end
pause
