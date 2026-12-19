#!/usr/bin/env bash
# 用固定的演示数据启动真实的 macps 窗口，按场景 × 外观 × 尺寸截图。
#
# 用法：scripts/screenshots.sh [dist/macps.app] [输出目录]
#
# 每个场景得到两张图：
#   window/<外观>/<场景>.png  —— screencapture -l 拍下的真实窗口（包含系统合成的玻璃材质和阴影）
#   inapp/<外观>/<场景>.png   —— 应用内 cacheDisplay 渲染的备用图（不含阴影，材质可能与屏幕不同）
# 弹窗类场景另外保存整个屏幕：screen/<外观>/<场景>.png
#
# 需要在有图形会话的 Mac 上运行；screencapture 可能需要“屏幕录制”权限。
set -uo pipefail

APP="${1:-dist/macps.app}"
OUT="${2:-dist/screenshots}"
BIN="$APP/Contents/MacOS/macps"
[[ -x "$BIN" ]] || { echo "找不到 ${BIN}，先运行 scripts/build-macos.sh" >&2; exit 1; }

rm -rf "$OUT"
mkdir -p "$OUT"
LOG="$OUT/screenshots.log"
: > "$LOG"

# 场景名 | 参数（都基于 --demo，数据固定且已脱敏）
SCENARIOS=(
  "main-900x600|--demo default --window-size 900x600 --select 1815"
  "main-1280x800|--demo default --window-size 1280x800 --select 1815"
  "main-1440x900|--demo default --window-size 1440x900 --select 1815"
  "main-1710x1112|--demo default --window-size 1710x1112 --select 1815"
  "background|--demo default --window-size 1280x800 --view bg --select 1902"
  "all-tree|--demo default --window-size 1280x800 --view all --tree YES --select 1815"
  "directory|--demo default --window-size 1280x800 --view dir:/Users/demo/Developer/storefront --select 1815"
  "search|--demo default --window-size 1280x800 --search postgres --select 1412"
  "search-empty|--demo default --window-size 1280x800 --search zzzz"
  "sidebar-hidden|--demo default --window-size 1280x800 --sidebar-hidden YES --select 1815"
  "inspector-hidden|--demo default --window-size 1280x800 --inspector-hidden YES"
  "no-selection|--demo default --window-size 1280x800"
  "multi-select|--demo default --window-size 1280x800 --select 1815,1902,1408"
  "other-user|--demo default --window-size 1280x800 --view all --select 158"
  "paused-feedback|--demo default --window-size 1280x800 --paused YES --feedback 已拷贝工作目录 --select 1815"
  "quit-confirm|--demo default --window-size 1280x800 --select 1815 --confirm-quit YES"
  "settings|--demo default --window-size 1280x800 --settings YES"
  "empty|--demo empty --window-size 1280x800 --view bg"
  "loading|--demo loading --window-size 1280x800"
  "error|--demo error --window-size 1280x800"
  "many|--demo many --window-size 1280x800 --select 20005"
  "long|--demo long --window-size 1280x800 --select 3001"
  "long-cjk|--demo long --window-size 1280x800 --select 3002"
)
FULLSCREEN=" quit-confirm settings "

failures=0
for appearance in light dark; do
  mkdir -p "$OUT/window/$appearance" "$OUT/inapp/$appearance" "$OUT/screen/$appearance"
  for entry in "${SCENARIOS[@]}"; do
    name="${entry%%|*}"
   for attempt in 1 2; do
    # shellcheck disable=SC2206
    args=(${entry#*|})
    idfile="$(mktemp)"
    rm -f "$idfile"
    # -ApplePersistenceIgnoreState：不恢复上一次截图留下的窗口状态（列宽、侧边栏等），保证每张图从同样的初始状态开始
    "$BIN" "${args[@]}" --appearance "$appearance" -ApplePersistenceIgnoreState YES \
      --window-id-file "$idfile" --screenshot "$OUT/inapp/$appearance/$name.png" \
      >>"$LOG" 2>&1 &
    pid=$!

    # 等应用写出窗口 ID
    for _ in $(seq 1 100); do
      [[ -s "$idfile" ]] && break
      sleep 0.2
    done
    if [[ -s "$idfile" ]]; then
      wid="$(cat "$idfile")"
      screencapture -x -o -l "$wid" "$OUT/window/$appearance/$name.png" >>"$LOG" 2>&1 \
        || echo "screencapture 失败：$appearance/$name" | tee -a "$LOG"
      if [[ "$FULLSCREEN" == *" $name "* ]]; then
        screencapture -x "$OUT/screen/$appearance/$name.png" >>"$LOG" 2>&1 || true
      fi
    else
      echo "超时：$appearance/$name 没有写出窗口 ID（第 $attempt 次）" | tee -a "$LOG"
      # 记下卡住时各线程的调用栈，方便找原因
      mkdir -p "$OUT/hangs"
      sample "$pid" 2 -file "$OUT/hangs/$appearance-$name.txt" >/dev/null 2>&1 || true
      failures=$((failures + 1))
    fi

    # 等应用自己退出，超时就结束它
    for _ in $(seq 1 50); do
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.2
    done
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    rm -f "$idfile"
    # 偶尔有一次启动慢、没赶上；重试一次，仍失败才算失败
    [[ -f "$OUT/window/$appearance/$name.png" || -f "$OUT/inapp/$appearance/$name.png" ]] && break
   done

    for kind in window inapp; do
      f="$OUT/$kind/$appearance/$name.png"
      if [[ -f "$f" ]]; then
        echo "$kind/$appearance/$name.png $(stat -f%z "$f") bytes $(sips -g pixelWidth -g pixelHeight "$f" 2>/dev/null | awk '/pixel/ {printf "%s ", $2}')" >>"$OUT/index.txt"
      else
        echo "$kind/$appearance/$name.png MISSING" >>"$OUT/index.txt"
      fi
    done
    echo "完成 $appearance/$name"
  done
done

find "$OUT/screen" -type d -empty -delete 2>/dev/null || true
echo "截图保存在 ${OUT}（失败 $failures 个）"
exit 0
