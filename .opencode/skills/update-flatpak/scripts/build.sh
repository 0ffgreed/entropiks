#!/bin/sh
# Build into a new directory so a failed run cannot select an old bundle.
set -eu

case "$#:${1-}" in
    0:) download=--disable-download ;;
    1:--allow-download) download=--disable-updates ;;
    *) echo "Usage: sh $0 [--allow-download]" >&2; exit 2 ;;
esac

app=io.github._0ffgreed.entropiks
if [ ! -f "$app.yml" ]; then
    echo "Run from the Entropiks repository root." >&2
    exit 1
fi

if command -v flatpak-builder >/dev/null 2>&1; then
    set -- flatpak-builder
else
    set -- flatpak run org.flatpak.Builder
fi

mkdir -p target
work=$(mktemp -d target/flatpak-update.XXXXXXXX)
"$@" "$download" --state-dir=target/flatpak-state --repo="$work/repo" \
    "$work/build" "$app.yml"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$work/repo" "$work/entropiks.flatpak" "$app" stable
printf 'Bundle: %s/entropiks.flatpak\n' "$work"
