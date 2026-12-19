#!/usr/bin/env bash
# 把 macps 打包成 macOS 应用（macps.app）。
#
# 用法：
#   scripts/bundle-macos.sh              # 编译当前架构，生成 dist/macps.app
#   scripts/bundle-macos.sh --universal  # 同时编译 Apple 芯片和 Intel，生成通用版
#   scripts/bundle-macos.sh --install    # 生成后复制到 /Applications
set -euo pipefail

cd "$(dirname "$0")/.."

APP_NAME="macps"
BUNDLE_ID="local.macps"
UNIVERSAL=0
INSTALL=0
for arg in "$@"; do
  case "$arg" in
    --universal) UNIVERSAL=1 ;;
    --install) INSTALL=1 ;;
    -h|--help) sed -n '2,7p' "$0"; exit 0 ;;
    *) echo "未知参数：$arg" >&2; exit 1 ;;
  esac
done

if [[ "$(uname)" != "Darwin" ]]; then
  echo "这个脚本需要在 macOS 上运行" >&2
  exit 1
fi

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

# ---- 编译 ----
if [[ $UNIVERSAL == 1 ]]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  cargo build --release --target aarch64-apple-darwin
  cargo build --release --target x86_64-apple-darwin
  BIN="target/universal/$APP_NAME"
  mkdir -p target/universal
  lipo -create -output "$BIN" \
    "target/aarch64-apple-darwin/release/$APP_NAME" \
    "target/x86_64-apple-darwin/release/$APP_NAME"
else
  cargo build --release
  BIN="target/release/$APP_NAME"
fi

# ---- 组装 .app ----
APP="dist/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/$APP_NAME"

# 图标：assets/icon.png → macps.icns
ICONSET="$(mktemp -d)/$APP_NAME.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z $double $double assets/icon.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/$APP_NAME.icns"
rm -rf "$(dirname "$ICONSET")"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>                <string>$APP_NAME</string>
  <key>CFBundleDisplayName</key>         <string>$APP_NAME</string>
  <key>CFBundleIdentifier</key>          <string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key>          <string>$APP_NAME</string>
  <key>CFBundleIconFile</key>            <string>$APP_NAME</string>
  <key>CFBundlePackageType</key>         <string>APPL</string>
  <key>CFBundleShortVersionString</key>  <string>$VERSION</string>
  <key>CFBundleVersion</key>             <string>$VERSION</string>
  <key>CFBundleDevelopmentRegion</key>   <string>zh_CN</string>
  <key>LSMinimumSystemVersion</key>      <string>11.0</string>
  <key>LSApplicationCategoryType</key>   <string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key>     <true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key> <true/>
</dict>
</plist>
PLIST

# 本地使用的临时签名（Apple 芯片上的程序必须有签名才能运行）
codesign --force --deep --sign - "$APP" >/dev/null

echo "已生成 $APP"

if [[ $INSTALL == 1 ]]; then
  rm -rf "/Applications/$APP_NAME.app"
  cp -R "$APP" /Applications/
  echo "已安装到 /Applications/$APP_NAME.app"
fi
