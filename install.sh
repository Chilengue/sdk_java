#!/bin/sh
# Instalador do SDK MZ para Linux/macOS
set -e
ROOT="$(cd "$(dirname "$0")" && pwd)"
command -v cargo >/dev/null || { echo "Rust nao encontrado: instale em https://rustup.rs"; exit 1; }
# RUSTUP_TOOLCHAIN ignora o rust-toolchain.toml (que e so para Windows)
(cd "$ROOT" && RUSTUP_TOOLCHAIN=stable cargo build --release -p mz -p jogo)
mkdir -p "$HOME/.mz/bin" "$HOME/.mz/examples"
cp "$ROOT/target/release/mz" "$ROOT/target/release/cobra" "$HOME/.mz/bin/"
cp "$ROOT"/mz/examples/*.mz "$HOME/.mz/examples/"
echo "MZ instalado em $HOME/.mz/bin"
echo "Adicione ao PATH:  export PATH=\"\$HOME/.mz/bin:\$PATH\""
