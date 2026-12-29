@echo off
setlocal
cd /d "%~dp0"
where cargo >nul 2>&1 || (echo Install Rust stable MSVC first. & pause & exit /b 1)
cargo build --release --target x86_64-pc-windows-msvc -p ds3_overlay_dll -p ds3_overlay_injector --features ds3_overlay_dll/dev-tools > build.log 2>&1
if errorlevel 1 (type build.log & pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\x86_64-pc-windows-msvc\release\ds3_overlay.dll dist\ || exit /b 1
copy /y target\x86_64-pc-windows-msvc\release\ds3_overlay_injector.exe dist\ || exit /b 1
if not exist dist\companion mkdir dist\companion
copy /y target\x86_64-pc-windows-msvc\release\companion\ds3_checks_extractor.exe dist\companion\ || exit /b 1
copy /y target\x86_64-pc-windows-msvc\release\companion\ds3_checks_extractor.pdb dist\companion\ || exit /b 1
if not exist dist\ds3_overlay.toml copy ds3_overlay.toml dist\
if not exist dist\tables\en mkdir dist\tables\en
if not exist dist\tables\fr mkdir dist\tables\fr
if not exist dist\tables\en\bosses.toml (
    if exist dist\bosses.toml (
        copy dist\bosses.toml dist\tables\en\bosses.toml || exit /b 1
    ) else (
        copy tables\en\bosses.toml dist\tables\en\bosses.toml || exit /b 1
    )
)
if not exist dist\tables\en\regions.toml (
    if exist dist\regions.toml (
        copy dist\regions.toml dist\tables\en\regions.toml || exit /b 1
    ) else (
        copy tables\en\regions.toml dist\tables\en\regions.toml || exit /b 1
    )
)
rem goods.toml is embedded in the DLL; preserve existing optional overrides.
if not exist dist\tables\fr\bosses.toml (
    copy tables\fr\bosses.toml dist\tables\fr\bosses.toml || exit /b 1
)
if not exist dist\tables\fr\regions.toml (
    copy tables\fr\regions.toml dist\tables\fr\regions.toml || exit /b 1
)
if not exist dist\tables\en\checks.toml (
    copy tables\en\checks.toml dist\tables\en\checks.toml || exit /b 1
)
if not exist dist\tables\fr\checks.toml (
    copy tables\fr\checks.toml dist\tables\fr\checks.toml || exit /b 1
)
if not exist dist\layouts mkdir dist\layouts
if not exist dist\layouts\dashboard.toml (
    copy layouts\dashboard.toml dist\layouts\ || exit /b 1
)
if not exist dist\layouts\french_challenge.toml (
    copy layouts\french_challenge.toml dist\layouts\ || exit /b 1
)
if not exist dist\assets\icons mkdir dist\assets\icons
for %%F in (assets\icons\*.png) do if exist "%%F" if not exist "dist\assets\icons\%%~nxF" copy "%%F" "dist\assets\icons\"
copy /y target\x86_64-pc-windows-msvc\release\layout_editor.html dist\ || exit /b 1
echo Development build OK. See dist.
pause
