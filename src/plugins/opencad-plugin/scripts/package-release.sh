#!/usr/bin/env bash
# Empacota o plugin para uma release do OpenCAD Studio.
#
# Uso: ./scripts/package-release.sh [versão]
#
# O Plugin Manager instala a partir dos *assets* da release, não do código:
# ele exige `plugin.toml` e a biblioteca nativa com o sufixo de plataforma
# (`macos-aarch64.dylib`, `macos-x86_64.dylib`, `linux-x86_64.so`,
# `windows-x86_64.dll`). Sem esse par o host responde "0 versões instaláveis".
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="${1:-}"
if [[ -n "$VERSION" ]]; then
  # Mantém Cargo.toml, plugin.toml e o binário na mesma versão.
  sed -i.bak "s/^version = \"[^\"]*\"$/version = \"$VERSION\"/" Cargo.toml
  sed -i.bak "s/^version = \"[^\"]*\"$/version = \"$VERSION\"/" plugin.toml
  rm -f Cargo.toml.bak plugin.toml.bak
fi

cargo build --release

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) SUFFIX="macos-aarch64"; LIB="libelectric_opencad_plugin.dylib" ;;
  Darwin-x86_64) SUFFIX="macos-x86_64"; LIB="libelectric_opencad_plugin.dylib" ;;
  Linux-x86_64) SUFFIX="linux-x86_64"; LIB="libelectric_opencad_plugin.so" ;;
  *) echo "plataforma não mapeada: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

EXT="${LIB##*.}"
DIST="dist"
rm -rf "$DIST"
mkdir -p "$DIST"
cp plugin.toml "$DIST/plugin.toml"
cp "target/release/$LIB" "$DIST/libelectric_opencad_plugin-$SUFFIX.$EXT"

echo "Pronto:"
ls -l "$DIST"
echo
VERSION_LINE="$(sed -n 's/^version = "\(.*\)"/\1/p' plugin.toml)"
echo "Publique com:"
echo "  gh release create v$VERSION_LINE \\"
echo "    $DIST/plugin.toml $DIST/libelectric_opencad_plugin-$SUFFIX.$EXT --title ..."
