#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

echo "==> Ensuring Flathub remote & GNOME 47 SDK + Rust extension..."
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub \
  org.gnome.Platform//47 \
  org.gnome.Sdk//47 \
  org.freedesktop.Sdk.Extension.rust-stable//24.08

echo "==> Building OmniCalc Flatpak..."
flatpak-builder --user --force-clean --repo=repo build-dir packaging/flatpak/io.github.efrj.Calculator.yml

echo "==> Exporting single-file bundle OmniCalc.flatpak..."
flatpak build-bundle repo OmniCalc.flatpak io.github.efrj.Calculator

if [[ "${1:-}" == "--install" ]]; then
  echo "==> Installing io.github.efrj.Calculator for current user..."
  flatpak install --user -y --reinstall ./OmniCalc.flatpak
  echo "==> Run with: flatpak run io.github.efrj.Calculator"
fi

echo "==> Done! Bundle created at: $ROOT_DIR/OmniCalc.flatpak"
