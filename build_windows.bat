@echo off
chcp 65001 >nul
cd /d "%~dp0"

where cargo >nul 2>&1
if errorlevel 1 (
  echo [错误] 未检测到 Rust / Cargo，请先安装: https://rustup.rs/
  pause
  exit /b 1
)

echo [1/3] 运行核心单元测试 ...
cargo test --workspace
if errorlevel 1 (
  echo 单元测试失败
  pause
  exit /b 1
)

echo [2/3] 构建 Release 单文件可执行程序 (Rust + Tauri v2) ...
cargo build --release --bin LKTool
if errorlevel 1 (
  echo 构建失败
  pause
  exit /b 1
)

echo [3/3] 整理输出产物 ...
if not exist dist mkdir dist
copy /y target\release\LKTool.exe dist\LKTool.exe >nul

echo.
echo 构建完成: %~dp0dist\LKTool.exe
pause
