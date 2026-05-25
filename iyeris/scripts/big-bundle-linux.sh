#!/usr/bin/env bash
# 本地 / CI 大包：依赖安装 → 前端与单测 →（可选）Tauri AppImage。
# 用法:
#   ./scripts/big-bundle-linux.sh           # 完整打包（需 WebKitGTK 等系统库）
#   ./scripts/big-bundle-linux.sh --skip-tauri   # 仅验证到 Vite 产物，不链 Tauri（无 GUI 依赖机器可过）

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="${HOME}/.cargo/bin:${PATH}"

info() { printf '%s\n' "[big-bundle] $*"; }
die() { printf '%s\n' "[big-bundle] ERROR: $*" >&2; exit 1; }

SKIP_TAURI=false
for arg in "$@"; do
  case "$arg" in
    --skip-tauri) SKIP_TAURI=true ;;
    -h|--help)
      sed -n '1,12p' "$0"
      exit 0
      ;;
  esac
done

have_pkg() { pkg-config --exists "$1" 2>/dev/null; }

info "ROOT=$ROOT"
info "node $(node -v 2>/dev/null || echo '?'), npm $(npm -v 2>/dev/null || echo '?')"
command -v npm >/dev/null || die "npm not found"

info "npm ci"
npm ci

info "sync-version + copy-vendor"
npm run sync-version
npm run copy-vendor

info "typecheck"
npm run typecheck

info "unit tests"
npm test -- --run

info "vite production build"
npm run build

if [[ "$SKIP_TAURI" == true ]]; then
  info "Skipping Tauri (--skip-tauri). dist/ is ready for inspection."
  exit 0
fi

if ! command -v pkg-config >/dev/null 2>&1; then
  die "pkg-config not found. Install build deps: npm run setup:deb (see repo README)."
fi

if ! have_pkg javascriptcoregtk-4.1 || ! have_pkg libsoup-3.0; then
  die "Missing WebKitGTK / libsoup (Tauri Linux deps). Run: npm run setup:deb  Or use --skip-tauri to verify the rest."
fi

if ! command -v cargo >/dev/null 2>&1; then
  die "cargo not found in PATH. Install Rust: https://rustup.rs/"
fi

info "Tauri release build (AppImage)"
node scripts/tauri-build.js --bundles appimage

info "OK. AppImage under: src-tauri/target/release/bundle/appimage/"
