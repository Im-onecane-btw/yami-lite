# hikari

Пиксельный шелл для niri в одном бинарнике, основан на [yami](https://github.com/Trendorin/yami).

## Установка

```sh
git clone https://github.com/wioletowa/yami-lite
cd hikari
./install.sh --desktop --privacy   # ядро и выбранные модули, в ~/.local/bin
```

Без флагов собирается только ядро. `./install.sh --all` — все модули, `--prefix DIR` — другая
папка, `--no-install` — только собрать. Без скрипта то же самое:
`cargo build --release --features desktop,privacy` (все — `--features full`).

Что делает скрипт после сборки:

- кладёт бинарник в `~/.local/bin` — заменой файла, так что работающий шелл не падает;
- ставит значок `hikari` и ярлык `hikari.desktop` в `~/.local/share`: из лаунчера
  `hikari` запускает шелл, а если он уже работает — открывает настройки, второй не стартует;
- запускает шелл в фоне: работающий перезапускается на месте (в игре или полноэкранном окне —
  нет, тогда `hikari restart --force`), не запущенный стартует через `setsid`, без терминала.

Автозапуск при входе — за niri (`spawn-at-startup` ниже), в его конфиг скрипт не пишет.

## NixOS и Nix

Есть флейк: пакет (сборка под компоновщик и набор модулей — те же флаги, что у `install.sh`),
оверлей, модуль NixOS и модуль home-manager.

```sh
nix run github:wioletowa/yami-lite                    # запустить шелл
nix build github:wioletowa/yami-lite                  # ./result/bin/hikari
nix build .#hikari-hyprland                           # под Hyprland
nix build .#default.override '{ features = [ "launcher" "snap" ]; }'
```

Под ключ — во флейке конфигурации:

```nix
{
  inputs.hikari.url = "github:wioletowa/yami-lite";

  # NixOS: пакет в систему и компоновщик
  imports = [ inputs.hikari.nixosModules.default ];
  programs.hikari = {
    enable = true;
    compositor = "niri";            # niri | hyprland | sway | umbriel | labwc
    extraPackages = with pkgs; [ tesseract zbar playerctl ];
  };
}
```

```nix
{
  # home-manager: настройки и автозапуск
  imports = [ inputs.hikari.homeManagerModules.default ];
  programs.hikari = {
    enable = true;
    autostart = true;               # или spawn-at-startup "hikari" в конфиге компоновщика
    settings = {                    # -> ~/.config/hikari/settings.json
      lang = "ru";
      palette = "ash";
      accent = "#5150b3";
    };
  };
}
```

Модули собираются с `wallhaven`, `desktop`, `recolor`, `launcher`, `clipboard` и `snap`. Свой набор —
`features` (см. таблицу ниже), компоновщик — `compositor`; `privacy` остаётся только у niri и umbriel.
`weather` тянет `onnxruntime`. `fan` требует `thfn-gtk`, его в nixpkgs нет — ставьте отдельно.
В обёртку пакета уже входят `wl-clipboard`, `curl`, `procps` и `util-linux`; остальное — через
`extraPackages` (NixOS) или `extraRuntimeDeps` (пакет).

## Модули

| флаг | фича | что даёт |
|---|---|---|
| `--fan` | `fan` | вентилятор thfn-gtk |
| `--wallhaven` | `wallhaven` | поиск и загрузка обоев с wallhaven.cc |
| `--desktop` | `desktop` | рабочий стол |
| `--recolor` | `recolor` | значки папок цвета акцента (Papirus, Neuwaita) |
| `--privacy` | `privacy` | Приватность окон при демонстрации экрана |
| `--weather` | `weather` | эффекты обоев: погода (снег, дождь, гроза, туман, свет), часы за объектом, вырезка объектов нейросетью (нужен onnxruntime) |
| `--visualizer` | `visualizer` | пиксельный визуализатор звука по краям экрана |
| `--launcher` | `launcher` | встроенный лаунчер: приложения, калькулятор, курсы и единицы, перевод (бывший dart) |
| `--clipboard` | `clipboard` | история буфера обмена: текст, код, цвета, картинки, файлы, закрепления, приват режим (бывший Vortex) |
| `--snap` | `snap` | скриншоты: область с разметкой, окно с рамкой и тенью, монитор, текст и QR (бывший ysnap) |

Что собрано — `hikari version` и настройки → «о шелле».

## sway, Hyprland, umbriel и labwc

По умолчанию шелл собирается под niri. Под другой компоновщик — флагом, вместе с любыми модулями:

| флаг | фича | компоновщик |
|---|---|---|
| `--sway` | `sway` | sway (i3-IPC, `$SWAYSOCK`) |
| `--hyprland` | `hyprland` | Hyprland (сокеты `$HYPRLAND_INSTANCE_SIGNATURE`) |
| `--umbriel` | `umbriel` | umbriel (`$UMBRIEL_SOCKET`) |
| `--labwc` | `labwc` | labwc ≥ 0.9 (протоколы Wayland, своего IPC нет) |

```sh
./install.sh --sway --all
```

Флаги взаимоисключающие. В такой сборке нет того, что умеет только niri: обзора, индикатора и цели
показа экрана, приватности окон (`--privacy` пропускается), рамок niri в перекраске. Свёрнутые окна
уходят в scratchpad (sway) или на спрятанный `special:hikari` (Hyprland), «развернуть» у sway — на весь
экран. Автозапуск — `exec hikari` в конфиге sway или `exec-once = hikari` у Hyprland.

umbriel умеет почти всё, что и niri: обзор, цель трансляции (`screencast-set-*`), приватность окон.
Отличия:

- свёрнутое окно — родное свёрнутое umbriel (он сворачивает только плавающие: плитка на это время
  становится плавающей); свёрнутое клавишей umbriel бар тоже прячет
- «скрыть из трансляции» прячет приложение окна в фокусе (прицела, как у niri, нет); правило
  `block_capture` прячет окно и из снимков экрана
- кто показывает экран, umbriel не говорит — в подсказке «через портал»
- шелл пишет рядом с `~/.config/umbriel/config.toml` свои файлы и подключает их в
  `[include.optional]`: `hikari-colors.toml` (перекраска → umbriel), `hikari-cursor.toml`,
  `hikari-hidden.toml`; перед первой правкой config.toml — копия `config.toml.hikari-bak`

Автозапуск — `autostart = ["hikari"]` в `[general]`, хоткеи — в `[keybinds]`:
`"Mod+D" = { action = "spawn hikari msg launcher", repeat = false }`.

У labwc своего IPC нет: шелл узнаёт окна по `wlr-foreign-toplevel-management` (заголовок, app-id,
фокус, свернуть, развернуть, закрыть), а столы — по `ext-workspace` (нужен labwc 0.9 или новее).
Отличия:

- протоколы не говорят, на каком столе окно: шелл помнит стол, где окно было в фокусе последним
- перенести окно на другой стол, сделать плавающим, переключить раскладку клавиатуры из шелла нельзя
- свёрнутое окно — родное свёрнутое labwc
- курсор шелл пишет в `~/.config/labwc/environment` (`XCURSOR_THEME`, `XCURSOR_SIZE`), он применится
  со следующим входом в labwc
- app-id окна (для правил и закреплённых) удобно смотреть через `lswt`
- «выйти из сеанса» в лаунчере — `labwc --exit`

Автозапуск — строка `hikari &` в `~/.config/labwc/autostart`.

В `~/.config/niri/config.kdl`:

```kdl
spawn-at-startup "hikari"

binds {
    Mod+S      { spawn "hikari" "msg" "settings"; }
    Mod+Escape { spawn "hikari" "msg" "power"; }
    Mod+L      { spawn "hikari" "msg" "lock"; }
}
```

С `--clipboard` — история буфера (`Mod+Shift+V`) и пауза записи, например перед паролями:

```kdl
binds {
    Mod+Shift+V      { spawn "hikari" "clipboard"; }
    Mod+Shift+Ctrl+V { spawn "hikari" "clipboard" "private"; }
}
```

История — в `~/.local/share/hikari/clipboard`; при первом запуске туда переносится история
Vortex (нужен `sqlite3`). Сам Vortex после этого не нужен: уберите его `spawn-at-startup` и бинд.

С `--snap` — скриншоты (нужен `wl-copy`; по желанию `tesseract`, `zbarimg`, `zenity` или `kdialog`):

```kdl
binds {
    Print      { spawn "hikari" "snap"; }            // область с разметкой
    Alt+Print  { spawn "hikari" "snap" "window"; }   // окно в фокусе с рамкой и тенью
    Ctrl+Print { spawn "hikari" "snap" "screen"; }   // монитор в фокусе
}
```

Enter — готово · Esc — выйти · пробел — лупа · 1–8 — инструменты · колесо — толщина · Tab — режим ·
Ctrl+Z / Ctrl+Shift+Z — отменить / вернуть · Ctrl+C — в буфер · Ctrl+S — сохранить как…
Настройки — вкладка «скриншоты»; при первом запуске туда переносится `~/.config/ysnap.json`.
Снимок окна с украшениями niri есть только в сборке под niri; у остальных компоновщиков —
область и монитор.

С `--visualizer` кайма по краям лежит над обоями, и в обзоре обе остаются на месте во весь экран —
если пустить их в фон обзора (столы при этом прозрачные):

```kdl
layout {
    background-color "transparent"
}
layer-rule {
    match namespace="^hikari-(wall|edge)$"
    place-within-backdrop true
}
```

## Кофеин и размер шрифта

ПКМ по пустому месту бара открывает панель управления. Кнопка «кофеин» рядом со временем
работы системы временно отключает автоблокировку и гашение экрана в шелле. Шелл также
просит компоновщик Wayland и logind не переводить систему в простой. Доступность этих
механизмов зависит от окружения. Вручную заблокировать экран или отправить компьютер
в сон можно по-прежнему. Повторный щелчок или выход из шелла выключает режим.

В настройки бара можно добавить модуль «кофеин» (`caffeine`). Та же команда для клавиши —
`hikari msg caffeine`.

Настройки → «шрифты и значки» → «размер шрифта» меняют основной текст интерфейса
от 12 до 20 логических пикселей (по умолчанию 16). Пример для командной строки —
`hikari config set fontSize 18`. У крупных часов и заголовков свои размеры.

## Питание, игры и лаунчер

- По щелчку на батарее можно выбрать профиль питания. Шелл показывает доступные
  режимы из power-profiles-daemon или совместимой службы, например tuned-ppd.
- Настройки → «игры» позволяют отметить приложения из списка .desktop
  (`gameDesktops`). Учитываются ID файла и StartupWMClass. В поле `gameApps`
  по-прежнему можно задать свои app-id и шаблоны.
- В настройках встроенного лаунчера выбери список или сетку (`launcher.view.style`
  принимает `list` и `grid`) и включи или скрой описания (`launcher.view.descriptions`).
  В сетке пустой запрос показывает все приложения. Стрелки перемещают выбор,
  Enter запускает приложение. Смешанные результаты и команды показываются списком.

## Тачпад в OSD

После переключения тачпада скрипт или компоновщик может передать новое состояние
командой `hikari msg touchpad on` или `hikari msg touchpad off`. Команда
показывает состояние. Переключение устройства выполняет сам скрипт или компоновщик.
В существующем конфиге включи «тачпад» в настройках OSD или в событиях островка.

Все команды: `hikari help`.

MIT, шрифты — OFL (`fonts/`).
