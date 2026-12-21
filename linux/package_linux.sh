#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
DIST_DIR="${PROJECT_DIR}/build/linux"
STAGE_DIR="${DIST_DIR}/rustnote-0.1.0-linux-x86_64"
TAR_OUT="${DIST_DIR}/rustnote-linux-x86_64.tar.gz"
SETUP_OUT="${DIST_DIR}/rustnote-linux-setup.sh"

cd "${PROJECT_DIR}"
cargo build --release

rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}"

cp -f "${PROJECT_DIR}/target/release/rustnote" "${STAGE_DIR}/rustnote"
cp -f "${PROJECT_DIR}/target/release/rustnote-transfer" "${STAGE_DIR}/rustnote-transfer"
cp -f "${PROJECT_DIR}/assets/rustnote.png" "${STAGE_DIR}/rustnote.png"
chmod 755 "${STAGE_DIR}/rustnote" "${STAGE_DIR}/rustnote-transfer"

cat > "${STAGE_DIR}/rustnote.desktop" << 'EOF'
[Desktop Entry]
Type=Application
Name=RustNote
Comment=OneNote-style note-taking app in Rust with built-in OneNote transfer tool
Exec=__INSTALL_BIN__
Icon=rustnote
Terminal=false
Categories=Office;Utility;
StartupNotify=true
EOF

cat > "${STAGE_DIR}/install.sh" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
APPS_DIR="${HOME}/.local/share/applications"
ICONS_DIR="${HOME}/.local/share/icons/hicolor/512x512/apps"

UNINSTALL=false
LAUNCH=false
SILENT=false

for arg in "$@"; do
  case "$arg" in
    --uninstall) UNINSTALL=true ;;
    --launch) LAUNCH=true ;;
    --silent) SILENT=true ;;
  esac
done

if $UNINSTALL; then
  rm -f "${BIN_DIR}/rustnote" "${BIN_DIR}/rustnote-transfer" \
        "${APPS_DIR}/rustnote.desktop" "${ICONS_DIR}/rustnote.png"
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APPS_DIR}" || true
  $SILENT || echo "Uninstalled RustNote."
  exit 0
fi

mkdir -p "${BIN_DIR}" "${APPS_DIR}" "${ICONS_DIR}"
install -m 755 "${SCRIPT_DIR}/rustnote" "${BIN_DIR}/rustnote"
install -m 755 "${SCRIPT_DIR}/rustnote-transfer" "${BIN_DIR}/rustnote-transfer"
install -m 644 "${SCRIPT_DIR}/rustnote.png" "${ICONS_DIR}/rustnote.png"
sed "s|__INSTALL_BIN__|${BIN_DIR}/rustnote|g" "${SCRIPT_DIR}/rustnote.desktop" > "${APPS_DIR}/rustnote.desktop"
chmod 644 "${APPS_DIR}/rustnote.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APPS_DIR}" || true

$SILENT || echo "Installed RustNote to ${BIN_DIR}/rustnote"
if $LAUNCH; then
  nohup "${BIN_DIR}/rustnote" >/dev/null 2>&1 &
fi
EOF
chmod 755 "${STAGE_DIR}/install.sh"

tar -C "${DIST_DIR}" -czf "${TAR_OUT}" "rustnote-0.1.0-linux-x86_64"

# Create self-extracting installer script (rustnote-linux-setup.sh)
cat > "${SETUP_OUT}" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
for arg in "$@"; do
  if [[ "$arg" == "--uninstall" ]]; then
    rm -f "${HOME}/.local/bin/rustnote" "${HOME}/.local/bin/rustnote-transfer" \
          "${HOME}/.local/share/applications/rustnote.desktop" \
          "${HOME}/.local/share/icons/hicolor/512x512/apps/rustnote.png"
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${HOME}/.local/share/applications" || true
    echo "Uninstalled RustNote."
    exit 0
  fi
done
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
ARCHIVE_LINE="$(awk '/^__ARCHIVE_BELOW__$/{print NR + 1; exit 0; }' "$0")"
tail -n +"${ARCHIVE_LINE}" "$0" | tar -xz -C "${TMP}"
"${TMP}/rustnote-0.1.0-linux-x86_64/install.sh" "$@"
exit 0
__ARCHIVE_BELOW__
EOF
cat "${TAR_OUT}" >> "${SETUP_OUT}"
chmod 755 "${SETUP_OUT}"

echo "Built Linux artifacts:"
ls -lh "${TAR_OUT}" "${SETUP_OUT}"
