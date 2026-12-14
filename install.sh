#!/bin/sh
# Сборка hikari с нужными модулями и установка в ~/.local/bin.
#   ./install.sh                         — только ядро
#   ./install.sh --fan --desktop         — ядро и выбранные модули
#   ./install.sh --all                   — всё, кроме --fan (его — отдельно)
#   ./install.sh --sway --all            — под sway (--hyprland, --umbriel, --labwc — под них; без них — niri)
#   ./install.sh --all --no-install      — только собрать (target/release/hikari)
set -eu

usage() {
    cat <<'EOF'
hikari installer

  --fan         ThinkPad fan control in the bar (thfn-gtk daemon)
  --wallhaven   Wallhaven wallpaper search and download
  --desktop     desktop icons from ~/Desktop, drag and drop, file clipboard
  --recolor     recolor folder icons to the accent (Papirus, Neuwaita)
  --privacy     hide app windows from screencasts (bar lock)
  --weather     wallpaper effects: weather (snow, rain, fog, light), clock behind
                an object, AI object cutout (needs onnxruntime)
  --launcher    built-in launcher: apps, calculator, currency, translation (curl, wl-copy)
  --clipboard   clipboard history: text, code, colours, images, files, pins, private mode
  --snap        screenshots: area with markup, window with frame and shadow, text and QR (wl-copy)
  --all         every module above except --fan (enable it separately)

  --sway        build for sway instead of niri
  --hyprland    build for Hyprland instead of niri
  --umbriel     build for umbriel instead of niri
  --labwc       build for labwc instead of niri
                (privacy needs niri or umbriel: it is left out of sway, Hyprland and labwc builds)

  --prefix DIR  install into DIR (default ~/.local/bin)
  --rename      move settings from the old name yami-lite (on by itself while traces remain)
  --no-install  only build
  -h, --help    this help
EOF
}

features=""
prefix="${HOME}/.local/bin"
install=1
wm=""
add() { features="${features:+$features,}$1"; }

while [ $# -gt 0 ]; do
    case "$1" in
        --fan) add fan ;;
        --wallhaven) add wallhaven ;;
        --desktop) add desktop ;;
        --recolor) add recolor ;;
        --privacy) add privacy ;;
        --weather | --walldepth) add weather ;;
        --launcher) add launcher ;;
        --clipboard) add clipboard ;;
        --snap) add snap ;;
        # модуль убран в 1.1.1; старые шеллы ещё передают его при обновлении
        --visualizer) ;;
        --all) add full ;;
        --sway | --hyprland | --umbriel | --labwc)
            if [ -n "$wm" ] && [ "$wm" != "${1#--}" ]; then
                echo "--sway, --hyprland, --umbriel and --labwc are mutually exclusive" >&2
                exit 2
            fi
            wm="${1#--}" ;;
        --prefix) shift; prefix="$1" ;;
        --rename) add rename ;;
        --no-install) install=0 ;;
        -h | --help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

[ -n "$wm" ] && add "$wm"

cd "$(dirname "$0")"
# следы старого имени — собрать с переездом настроек (src/rename.rs); потом фича выключится сама
case ",$features," in *,rename,*) ;; *)
    for old in "${XDG_CONFIG_HOME:-$HOME/.config}/yami-lite" "${XDG_DATA_HOME:-$HOME/.local/share}/yami-lite" \
               "${XDG_CACHE_HOME:-$HOME/.cache}/yami-lite" "${XDG_STATE_HOME:-$HOME/.local/state}/yami-lite" \
               "$prefix/yami-lite" "${XDG_DATA_HOME:-$HOME/.local/share}/icons/yami-icons" \
               "${XDG_DATA_HOME:-$HOME/.local/share}"/icons/hicolor/*/apps/yami-* \
               "${XDG_STATE_HOME:-$HOME/.local/state}"/hikari/yami-* \
               "${XDG_STATE_HOME:-$HOME/.local/state}"/hikari/pam/yami-*; do
        if [ -e "$old" ] || [ -L "$old" ]; then
            add rename
            echo "migrating from yami (old name)"
            break
        fi
    done ;;
esac
echo "building hikari for ${wm:-niri} with: ${features:-core only}"
if [ -n "$features" ]; then
    cargo build --release --features "$features"
else
    cargo build --release
fi
# обновлялка шелла под старым именем (≤ 1.1.2) забирает target/release/yami-lite: отдать ей
# hikari под этим именем — запустившись, он сам переселится в hikari (src/rename.rs)
case ",$features," in *,rename,*) cp -f target/release/hikari target/release/yami-lite ;; esac

if [ "$install" = 1 ]; then
    mkdir -p "$prefix"
    # заменить файл, а не писать в него: запущенный шелл держит старый бинарник
    cp target/release/hikari "$prefix/hikari.new"
    mv -f "$prefix/hikari.new" "$prefix/hikari"
    echo "installed: $prefix/hikari"
    # значок и ярлык: `hikari` запускает шелл, а работающему открывает настройки
    # (окно настроек, app-id hikari-settings, — со своим значком)
    data="${XDG_DATA_HOME:-$HOME/.local/share}"
    mkdir -p "$data/icons/hicolor/scalable/apps" "$data/applications"
    cp assets/hikari.svg "$data/icons/hicolor/scalable/apps/hikari.svg"
    cp assets/hikari.desktop "$data/applications/hikari.desktop"
    rm -f "$data/applications/hikari-settings.desktop"
    # лаунчеры и тема значков подхватят сразу, без перезахода
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$data/applications" || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$data/icons/hicolor" || true
    echo "desktop entry: $data/applications/hikari.desktop (icon hikari)"
    "$prefix/hikari" version
    # запустить новый бинарник в фоне: работающий шелл перезапускается сам (exec на месте —
    # остаётся ребёнком компоновщика), иначе — новый сеанс без терминала, вывод в никуда
    if [ -n "${WAYLAND_DISPLAY:-}" ]; then
        # шелл под старым именем (yami-lite) слушает свой сокет — остановить, чтобы не было двух
        if [ -f "$prefix/yami-lite" ] && [ ! -L "$prefix/yami-lite" ] \
            && "$prefix/yami-lite" msg ping >/dev/null 2>&1; then
            "$prefix/yami-lite" msg quit || true
            sleep 0.5
            echo "old yami-lite shell stopped; hikari moves its settings on start"
        fi
        if "$prefix/hikari" msg ping >/dev/null 2>&1; then
            "$prefix/hikari" restart && echo "shell restarted" || echo "shell not restarted: hikari restart --force"
        else
            setsid -f "$prefix/hikari" </dev/null >/dev/null 2>&1
            echo "shell started in background"
        fi
    fi
fi
