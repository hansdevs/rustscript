#!/bin/sh

set -e

REPO="hansdevs/rustscript"

friendly_platform() {
    OS_RAW="$(uname -s)"
    ARCH_RAW="$(uname -m)"

    case "$OS_RAW" in
        Darwin)              OS_TAG="darwin";  OS_NICE="macOS" ;;
        Linux)               OS_TAG="linux";   OS_NICE="Linux" ;;
        MINGW*|MSYS*|CYGWIN*) OS_TAG="windows"; OS_NICE="Windows" ;;
        *) echo "  ✗ Sorry, $OS_RAW isn't supported yet."; exit 1 ;;
    esac

    case "$ARCH_RAW" in
        x86_64|amd64)  ARCH_TAG="x86_64";  ARCH_NICE="x86-64 (Intel/AMD)" ;;
        arm64|aarch64) ARCH_TAG="aarch64";  ARCH_NICE="ARM64 (Apple Silicon / Ampere)" ;;
        *) echo "  ✗ Sorry, $ARCH_RAW isn't supported yet."; exit 1 ;;
    esac

    if [ "$OS_TAG" = "windows" ]; then
        BINARY_NAME="rustscript-${OS_TAG}-${ARCH_TAG}.exe"
    else
        BINARY_NAME="rustscript-${OS_TAG}-${ARCH_TAG}"
    fi
}

pick_install_dir() {
    if [ -n "$INSTALL_DIR" ]; then return; fi

    OLD_IFS="$IFS"
    IFS=':'
    for dir in $PATH; do
        case "$dir" in
            "$HOME"/.local/bin|"$HOME"/.cargo/bin|"$HOME"/bin|"$HOME"/.bin)
                if [ -d "$dir" ] && [ -w "$dir" ]; then
                    INSTALL_DIR="$dir"
                    IFS="$OLD_IFS"
                    return
                fi
                ;;
        esac
    done
    IFS="$OLD_IFS"

    INSTALL_DIR="$HOME/.local/bin"
}

check_path() {
    case ":$PATH:" in
        *":$INSTALL_DIR:"*) NEEDS_PATH=0; return ;;
    esac

    NEEDS_PATH=1

    SHELL_NAME="$(basename "${SHELL:-/bin/sh}")"
    case "$SHELL_NAME" in
        zsh)  RC_FILE="$HOME/.zshrc" ;;
        bash)
            if [ -f "$HOME/.bash_profile" ]; then
                RC_FILE="$HOME/.bash_profile"
            else
                RC_FILE="$HOME/.bashrc"
            fi
            ;;
        fish) RC_FILE="$HOME/.config/fish/config.fish" ;;
        *)    RC_FILE="" ;;
    esac

    if [ -n "$RC_FILE" ] && [ -t 0 ]; then
        echo "  ⚠  $INSTALL_DIR isn't on your PATH yet."
        printf "     Add it to %s automatically? [Y/n] " "$RC_FILE"
        read -r yn
        case "$yn" in
            [Nn]*)
                ADD_TO_PATH=0
                ;;
            *)
                ADD_TO_PATH=1
                ;;
        esac
    else
        ADD_TO_PATH=0
    fi
}

apply_path_fix() {
    if [ "$NEEDS_PATH" = "0" ]; then return; fi

    if [ "$ADD_TO_PATH" = "1" ]; then
        if [ "$SHELL_NAME" = "fish" ]; then
            LINE="fish_add_path $INSTALL_DIR"
        else
            LINE="export PATH=\"$INSTALL_DIR:\$PATH\""
        fi
        echo "" >> "$RC_FILE"
        echo "# Added by RustScript installer" >> "$RC_FILE"
        echo "$LINE" >> "$RC_FILE"
        echo "  ✓ PATH updated in $RC_FILE. Restart your terminal or run:"
        echo "    source $RC_FILE"
    else
        echo ""
        echo "  When you're ready, add this to your shell config:"
        echo "    export PATH=\"$INSTALL_DIR:\$PATH\""
    fi
}

resolve_version() {
    if [ -n "$RUSTSCRIPT_VERSION" ]; then
        VERSION="$RUSTSCRIPT_VERSION"
        return
    fi

    printf "  Checking latest release... "
    VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
        | grep '"tag_name"' | head -1 | sed 's/.*"tag_name": *"//;s/".*//')"

    if [ -z "$VERSION" ]; then
        echo "failed."
        echo ""
        echo "  Couldn't reach GitHub. You can install a specific version:"
        echo "    RUSTSCRIPT_VERSION=v0.2.1 sh install.sh"
        exit 1
    fi
    echo "$VERSION"
}

verify_checksum() {
    SUMS_URL="https://github.com/${REPO}/releases/download/${VERSION}/SHA256SUMS"

    if ! curl -fsSL -o "${TMP}/SHA256SUMS" "$SUMS_URL" 2>/dev/null; then
        echo "  ⚠  Release $VERSION publishes no checksums, so the download was not checked."
        return
    fi

    EXPECTED="$(awk -v name="$BINARY_NAME" '$2 == name || $2 == "*" name { print $1 }' "${TMP}/SHA256SUMS")"

    if command -v sha256sum >/dev/null 2>&1; then
        ACTUAL="$(sha256sum "${TMP}/rustscript" | awk '{ print $1 }')"
    elif command -v shasum >/dev/null 2>&1; then
        ACTUAL="$(shasum -a 256 "${TMP}/rustscript" | awk '{ print $1 }')"
    else
        echo "  ⚠  No sha256sum or shasum here, so the download was not checked."
        return
    fi

    if [ -z "$EXPECTED" ] || [ "$EXPECTED" != "$ACTUAL" ]; then
        echo "  ✗ The download does not match the checksum published with $VERSION."
        echo "    Nothing was installed."
        exit 1
    fi

    echo "  ✓ Checksum matches"
}

install() {
    URL="https://github.com/${REPO}/releases/download/${VERSION}/${BINARY_NAME}"

    echo ""
    echo "  ┌──────────────────────────────────────┐"
    echo "  │  Installing RustScript               │"
    echo "  └──────────────────────────────────────┘"
    echo ""
    echo "    Version      $VERSION"
    echo "    Platform     $OS_NICE · $ARCH_NICE"
    echo "    Destination  $INSTALL_DIR/rustscript"
    echo ""

    check_path

    echo ""
    TMP="$(mktemp -d)"
    trap 'rm -rf "$TMP"' EXIT

    printf "  Downloading... "
    if ! curl -fSL -o "${TMP}/rustscript" "$URL" 2>/dev/null; then
        echo "failed."
        echo ""
        echo "  Could not download the binary."
        echo "  Make sure release $VERSION has a build for $OS_NICE $ARCH_NICE."
        echo "  Releases → https://github.com/${REPO}/releases"
        exit 1
    fi
    echo "done."

    verify_checksum

    chmod +x "${TMP}/rustscript"

    FILE_SIZE=$(wc -c < "${TMP}/rustscript" | tr -d ' ')
    if [ "$FILE_SIZE" -lt 50000 ]; then
        echo "  ✗ Download looks wrong (only ${FILE_SIZE} bytes)."
        echo "    Expected a binary, got something else."
        echo "    Releases → https://github.com/${REPO}/releases"
        rm -rf "$TMP"
        exit 1
    fi

    if ! "${TMP}/rustscript" --version >/dev/null 2>&1; then
        echo "  ✗ Binary downloaded but won't run on this system."
        echo "    This can happen if you're on an unsupported platform."
        echo "    Releases → https://github.com/${REPO}/releases"
        rm -rf "$TMP"
        exit 1
    fi

    INSTALLED_VERSION="$("${TMP}/rustscript" --version 2>&1)"
    printf "  ✓ Verified: %s\n" "$INSTALLED_VERSION"

    mkdir -p "$INSTALL_DIR" 2>/dev/null || {
        echo "  Need sudo to create $INSTALL_DIR"
        sudo mkdir -p "$INSTALL_DIR"
    }

    if [ -w "$INSTALL_DIR" ]; then
        mv "${TMP}/rustscript" "${INSTALL_DIR}/rustscript"
    else
        echo "  Need sudo to write to $INSTALL_DIR"
        sudo mv "${TMP}/rustscript" "${INSTALL_DIR}/rustscript"
    fi

    echo "  ✓ Installed to $INSTALL_DIR/rustscript"

    apply_path_fix

    echo ""

    if command -v rustscript >/dev/null 2>&1; then
        LIVE_VERSION="$(rustscript --version 2>&1)"
        echo "  ┌──────────────────────────────────────┐"
        echo "  │  You're all set!                     │"
        echo "  └──────────────────────────────────────┘"
        echo ""
        echo "  $LIVE_VERSION is ready to use."
    elif [ "$NEEDS_PATH" = "1" ] && [ "$ADD_TO_PATH" = "1" ]; then
        echo "  ┌──────────────────────────────────────┐"
        echo "  │  Almost there!                       │"
        echo "  └──────────────────────────────────────┘"
        echo ""
        echo "  The binary is installed and verified, but your terminal needs"
        echo "  to reload the PATH change. Run:"
        echo ""
        echo "    source $RC_FILE"
    else
        echo "  Done! Once your PATH includes $INSTALL_DIR, you're good to go."
    fi

    echo ""
    echo "  Start a project:"
    echo "    rustscript new counter        A page with Rust behind it"
    echo "    rustscript new hello --page   A page on its own, no Rust needed"
    echo "    rustscript new pong --pong    A small game"
    echo ""
    echo "  Then, inside the project folder:"
    echo "    rustscript dev                Serve it and reload as you save"
    echo "    rustscript build              Write the web version into dist/"
    echo "    rustscript run                Open it in a native window"
    echo "    rustscript help               Every command"
    echo ""
    echo "  A project with Rust behind it also needs Rust 1.88 or newer and:"
    echo "    rustup target add wasm32-unknown-unknown"
    echo ""
    echo "  Docs → https://hansdevs.github.io/rustscript/"
    echo ""
}

echo ""
echo "RustScript Installer :3"
echo ""

friendly_platform
pick_install_dir
resolve_version
install
