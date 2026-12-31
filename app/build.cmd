@echo off
set "PATH=C:\Tools\winlibs\mingw64\bin;%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0"
set "KIT=.."
if exist ..\kit\compose.yml set "KIT=..\kit"
git -C "%KIT%" archive --format=zip -o "%~dp0payload.zip" --add-file="%~dp0THIRD-PARTY.txt" HEAD compose.yml box lab source LICENSE NOTICE || exit /b 1
dlltool -d loader\WebView2Loader.def --output-delaylib loader\libWebView2Loader.dll.a || exit /b 1
set "RUSTFLAGS=-L native=%~dp0loader -C link-arg=-ldelayimp --remap-path-prefix=%USERPROFILE%\.cargo=cargo --remap-path-prefix=%~dp0=app\"
cargo build --release %*
