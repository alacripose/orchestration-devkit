@echo off
rem Build the family devkit with the MSVC environment cargo's vswhom-sys dependency needs.
call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
if errorlevel 1 (
  echo vcvars-failed
  exit /b 1
)
set CARGO_TARGET_DIR=F:\Documents\systems_orchestration_manager\orchestration-devkit\target
cd /d F:\Documents\systems_orchestration_manager\orchestration-devkit
cargo build --release --bin devkit-example > target\build.log 2>&1
echo exit=%ERRORLEVEL% >> target\build.log
