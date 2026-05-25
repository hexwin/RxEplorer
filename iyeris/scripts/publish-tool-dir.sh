#!/usr/bin/env bash
# 将 Tauri release 编译产物（src-tauri/target/release/bundle/）复制到本机固定目录，便于当作本地工具集使用。
#
# 用法（在 iyeris 目录下执行，或通过 npm run publish:tool）:
#   bash scripts/publish-tool-dir.sh              # 默认复制到 ~/tool/RxExplorer
#   bash scripts/publish-tool-dir.sh /other/dir   # 指定目标目录
#   RXEXPLORER_TOOL_DIR=/other/dir bash scripts/publish-tool-dir.sh
#   bash scripts/publish-tool-dir.sh --clean      # 复制前清空目标目录内已有内容
#   bash scripts/publish-tool-dir.sh -n           # 仅打印将要执行的操作，不复制
#
# 前置: 已生成 bundle（例如 npm run tauri:bundle:linux）。

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="${ROOT}/src-tauri/target/release/bundle"

info() { printf '%s\n' "[publish-tool] $*"; }
die() { printf '%s\n' "[publish-tool] ERROR: $*" >&2; exit 1; }

CLEAN=false
DRY_RUN=false
DEST_ARG=""

for arg in "$@"; do
  case "$arg" in
    --clean) CLEAN=true ;;
    -n|--dry-run) DRY_RUN=true ;;
    -h|--help)
      sed -n '1,15p' "$0"
      exit 0
      ;;
    -*)
      die "unknown option: $arg (try --help)"
      ;;
    *)
      if [[ -n "$DEST_ARG" ]]; then
        die "unexpected extra argument: $arg"
      fi
      DEST_ARG="$arg"
      ;;
  esac
done

DEST="${DEST_ARG:-${RXEXPLORER_TOOL_DIR:-$HOME/tool/RxExplorer}}"

if [[ ! -d "$SRC" ]]; then
  die "bundle 目录不存在: $SRC — 请先在本目录执行例如: npm run tauri:bundle:linux"
fi

if ! find "$SRC" -mindepth 1 -maxdepth 1 | read -r; then
  die "bundle 目录为空: $SRC — 请先完成 Tauri 打包。"
fi

info "SRC=$SRC"
info "DEST=$DEST"

if [[ "$DRY_RUN" == true ]]; then
  if [[ "$CLEAN" == true ]]; then
    info "dry-run: would empty $DEST then copy bundle contents from $SRC"
  else
    info "dry-run: would merge-copy bundle contents from $SRC -> $DEST"
  fi
  exit 0
fi

mkdir -p "$DEST"

if [[ "$CLEAN" == true ]]; then
  info "cleaning contents of: $DEST"
  # shellcheck disable=SC2115
  rm -rf "${DEST:?}/"*
fi

info "copying..."
cp -a "${SRC}/." "${DEST}/"

info "done. Example AppImage may be under: $DEST/appimage/"
ls -la "$DEST" 2>/dev/null || true
