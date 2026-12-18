#!/bin/sh
# Drift Buddy installer for macOS, Linux and Git Bash on Windows.
# Downloads the prebuilt release for this computer (nothing to build) and runs `drift setup`.
#   curl -fsSL https://raw.githubusercontent.com/omerAJ/drift-buddy/main/install.sh | sh
set -eu

REPO="omerAJ/drift-buddy"

os=$(uname -s)
arch=$(uname -m)
case "$os" in
  Darwin)
    # A shell running under Rosetta reports x86_64 on an Apple Silicon Mac.
    if [ "$arch" = "arm64" ] || [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = "1" ]; then
      name="macos-arm64"
    else
      name="macos-x64"
    fi
    exe="drift" ;;
  Linux)
    case "$arch" in
      x86_64 | amd64) name="linux-x64" ;;
      *) echo "Sorry, there's no ready-made Drift Buddy for Linux on $arch yet."; exit 1 ;;
    esac
    exe="drift" ;;
  MINGW* | MSYS* | CYGWIN*)
    name="windows-x64"
    exe="drift.exe" ;;
  *) echo "Sorry, there's no ready-made Drift Buddy for $os yet."; exit 1 ;;
esac

file="drift-buddy-$name.tar.gz"
url="https://github.com/$REPO/releases/latest/download/$file"
dir=$(mktemp -d 2>/dev/null || mktemp -d -t drift-buddy)

echo "🫧 Downloading Drift Buddy ($name)…"
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "$url" -o "$dir/$file"
elif command -v wget >/dev/null 2>&1; then
  wget -q "$url" -O "$dir/$file"
else
  echo "Need curl or wget to download Drift Buddy."; exit 1
fi
(cd "$dir" && tar -xzf "$file")

if "$dir/$exe" setup "$@"; then status=0; else status=$?; fi
rm -rf "$dir"
exit $status
