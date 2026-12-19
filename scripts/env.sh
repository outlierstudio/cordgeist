# Source from the repository root. Ignore incomplete local toolchain directories.
export RUSTUP_AUTO_INSTALL=0
if [[ -x "$PWD/.tools/cargo/bin/cargo" ]]; then
    export CARGO_HOME="$PWD/.tools/cargo"
    export RUSTUP_HOME="$PWD/.tools/rustup"
    export PATH="$CARGO_HOME/bin:$PATH"
elif ! command -v cargo >/dev/null && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
