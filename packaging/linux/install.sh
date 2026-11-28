#!/bin/sh
# QuickEdit3D for Linux: installs for the current user, no root needed.
#   ./install.sh              add the quickedit3d command, a menu entry and the icon
#   ./install.sh --uninstall  remove them again
set -e
here="$(cd "$(dirname "$0")" && pwd)"
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
apps="$data/applications"
icons="$data/icons/hicolor/256x256/apps"
scalable="$data/icons/hicolor/scalable/apps"

if [ "$1" = "--uninstall" ]; then
    rm -f "$bin/quickedit3d" "$apps/quickedit3d.desktop" "$icons/quickedit3d.png" "$data/icons/hicolor/scalable/apps/quickedit3d.svg"
    update-desktop-database "$apps" 2>/dev/null || true
    echo "QuickEdit3D removed."
    exit 0
fi

mkdir -p "$bin" "$apps" "$icons" "$scalable"
install -m 755 "$here/quickedit3d" "$bin/quickedit3d"
install -m 644 "$here/quickedit3d.png" "$icons/quickedit3d.png"
install -m 644 "$here/quickedit3d.svg" "$scalable/quickedit3d.svg"
sed "s|^Exec=.*|Exec=\"$bin/quickedit3d\" %F|" "$here/quickedit3d.desktop" > "$apps/quickedit3d.desktop"
chmod 644 "$apps/quickedit3d.desktop"
update-desktop-database "$apps" 2>/dev/null || true
gtk-update-icon-cache -q "$data/icons/hicolor" 2>/dev/null || true

echo "QuickEdit3D installed: find it in your applications menu, or run $bin/quickedit3d"
case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "(Add $bin to your PATH to start it by typing quickedit3d.)" ;;
esac
