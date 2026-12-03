#!/bin/sh
# Installs the latest `corvia` binary from GitHub releases:
#   curl -fsSL https://raw.githubusercontent.com/Giro1230/corvia/main/install.sh | sh
# CORVIA_VERSION=v0.1.1 picks a version, CORVIA_INSTALL_DIR the folder (default ~/.local/bin).
set -eu

repo=Giro1230/corvia
dir=${CORVIA_INSTALL_DIR:-$HOME/.local/bin}

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) target=aarch64-apple-darwin ;;
  Darwin-x86_64) target=x86_64-apple-darwin ;;
  Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-gnu ;;
  *) echo "no prebuilt corvia for $(uname -s) $(uname -m); build it: cargo install --git https://github.com/$repo corvia" >&2; exit 1 ;;
esac

if [ -n "${CORVIA_VERSION:-}" ]; then
  url=https://github.com/$repo/releases/download/$CORVIA_VERSION/corvia-$target.tar.gz
else
  url=https://github.com/$repo/releases/latest/download/corvia-$target.tar.gz
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
echo "downloading $url"
curl -fsSL "$url" -o "$tmp/corvia.tar.gz"
curl -fsSL "$url.sha256" -o "$tmp/sum"
want=$(cut -d' ' -f1 "$tmp/sum")
if command -v sha256sum >/dev/null; then got=$(sha256sum "$tmp/corvia.tar.gz" | cut -d' ' -f1)
else got=$(shasum -a 256 "$tmp/corvia.tar.gz" | cut -d' ' -f1); fi
[ "$want" = "$got" ] || { echo "checksum mismatch" >&2; exit 1; }

tar -xzf "$tmp/corvia.tar.gz" -C "$tmp"
mkdir -p "$dir"
mv "$tmp/corvia" "$dir/corvia"
chmod +x "$dir/corvia"
echo "installed $dir/corvia"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "add it to your PATH: export PATH=\"$dir:\$PATH\"" ;;
esac
