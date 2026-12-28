param([ValidateSet('check','test','clippy','fmt','build','dev')][string]$Action='check')
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$toolRoot = $env:POWERWATCH_TOOLCHAIN_ROOT
if ($toolRoot) {
  $sdk = Join-Path $toolRoot 'winsdk2'
  $llvm = Join-Path $toolRoot 'llvm\llvm-mingw-20261215-ucrt-x86_64\bin'
  $bin = Join-Path $toolRoot 'bin'
  foreach ($item in @("$bin\lld-link.exe","$bin\clang-cl.exe","$sdk\crt\lib\x86_64","$sdk\sdk\lib\um\x86_64")) { if (!(Test-Path -LiteralPath $item)) { throw "Missing build prerequisite $item" } }
  $env:PATH = "$bin;$llvm;$env:PATH"
  $env:LIB = "$sdk\crt\lib\x86_64;$sdk\sdk\lib\ucrt\x86_64;$sdk\sdk\lib\um\x86_64"
  $env:INCLUDE = "$sdk\crt\include;$sdk\sdk\include\ucrt;$sdk\sdk\include\shared;$sdk\sdk\include\um"
  $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$bin\lld-link.exe"
  $env:CC = 'clang-cl.exe'
  $env:CXX = 'clang-cl.exe'
  $env:CC_PREFER_CLANG_CL_OVER_MSVC = '1'
  $env:AR = 'lib.exe'
  $env:RC = 'rc.exe'
}
$ErrorActionPreference = 'Continue'
switch ($Action) {
 'check' { cargo check --manifest-path src-tauri/Cargo.toml --locked }
 'test' { cargo test --manifest-path src-tauri/Cargo.toml --locked }
 'clippy' { cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings }
 'fmt' { cargo fmt --manifest-path src-tauri/Cargo.toml -- --check }
 'build' { npm.cmd run tauri -- build --target x86_64-pc-windows-msvc }
 'dev' { npm.cmd run tauri -- dev }
}
exit $LASTEXITCODE
