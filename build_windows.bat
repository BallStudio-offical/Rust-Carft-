@echo off
chcp 65001 >nul
title RustCraft+ - Build
echo Проверка Rust...
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust не найден. Установи его с https://rustup.rs/
  pause
  exit /b 1
)
echo Сборка оптимизированного EXE...
cargo build --release
if errorlevel 1 (
  echo Ошибка сборки.
  pause
  exit /b 1
)
echo.
echo ГОТОВО: target\release\rustcraft_plus.exe
pause
