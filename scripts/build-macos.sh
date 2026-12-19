#!/usr/bin/env bash
# 编译 macps（Rust 核心 + SwiftUI 前端）并打包成 macOS 应用。
#
# 用法：
#   scripts/build-macos.sh                 # 生成 dist/macps.app
#   scripts/build-macos.sh --zip           # 另外生成 dist/macps-<版本>.zip（用 ditto 打包）
#   scripts/build-macos.sh --dmg           # 另外生成 dist/macps-<版本>.dmg 安装镜像
#   scripts/build-macos.sh --install       # 生成后复制到 /Applications
#   scripts/build-macos.sh --debug         # 用 debug 配置编译（更快）
#
# 需要：Xcode 27（含 macOS 27 SDK）、Rust stable。只支持 Apple 芯片。
set -euo pipefail

cd "$(dirname "$0")/.."

APP_NAME="macps"
BUNDLE_ID="local.macps"
MIN_MACOS="27.0"
RUST_TARGET="aarch64-apple-darwin"
ZIP=0; DMG=0; INSTALL=0; CONFIG=release
for arg in "$@"; do
  case "$arg" in
    --zip) ZIP=1 ;;
    --dmg) DMG=1 ;;
    --install) INSTALL=1 ;;
    --debug) CONFIG=debug ;;
    -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
    *) echo "未知参数：$arg" >&2; exit 1 ;;
  esac
done

if [[ "$(uname)" != "Darwin" ]]; then
  echo "这个脚本需要在 macOS 上运行" >&2
  exit 1
fi

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

# ---- 1. Rust 核心 → 静态库 → XCFramework ----
echo "==> 编译 Rust 核心（${RUST_TARGET}）"
rustup target add "$RUST_TARGET" >/dev/null 2>&1 || true
CARGO_FLAGS=(--lib --target "$RUST_TARGET")
[[ $CONFIG == release ]] && CARGO_FLAGS+=(--release)
MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS" cargo build "${CARGO_FLAGS[@]}"
LIB="target/$RUST_TARGET/$CONFIG/libmacps.a"

XCF="macos/Frameworks/MacpsCore.xcframework"
rm -rf "$XCF"
mkdir -p macos/Frameworks
xcodebuild -create-xcframework -library "$LIB" -headers include -output "$XCF" >/dev/null

# ---- 2. SwiftUI 前端 ----
echo "==> 编译 SwiftUI 前端（${CONFIG}）"
swift build --package-path macos -c "$CONFIG" --arch arm64
BIN_DIR="$(swift build --package-path macos -c "$CONFIG" --arch arm64 --show-bin-path)"

# ---- 3. 组装 .app ----
APP="dist/$APP_NAME.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN_DIR/$APP_NAME" "$APP/Contents/MacOS/$APP_NAME"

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
  <key>CFBundleLocalizations</key>       <array><string>zh-Hans</string></array>
  <key>LSMinimumSystemVersion</key>      <string>$MIN_MACOS</string>
  <key>LSApplicationCategoryType</key>   <string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key>     <true/>
</dict>
</plist>
PLIST

# 本地测试用的临时签名（不是正式分发签名，也没有公证）
codesign --force --deep --sign - "$APP"
echo "==> 已生成 $APP"

if [[ $ZIP == 1 ]]; then
  ZIP_PATH="dist/$APP_NAME-$VERSION.zip"
  rm -f "$ZIP_PATH"
  ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP_PATH"
  echo "==> 已生成 $ZIP_PATH"
fi

if [[ $DMG == 1 ]]; then
  DMG_PATH="dist/$APP_NAME-$VERSION.dmg"
  STAGE="$(mktemp -d)"
  cp -R "$APP" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  rm -f "$DMG_PATH"
  hdiutil create -volname "$APP_NAME $VERSION" -srcfolder "$STAGE" \
    -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$DMG_PATH" >/dev/null
  rm -rf "$STAGE"
  echo "==> 已生成 $DMG_PATH"
fi

if [[ $INSTALL == 1 ]]; then
  rm -rf "/Applications/$APP_NAME.app"
  cp -R "$APP" /Applications/
  echo "==> 已安装到 /Applications/$APP_NAME.app"
fi
