# yami-lite

Пиксельный шелл для niri в одном бинарнике, основан на [yami](https://github.com/Trendorin/yami).

## Установка

```sh
git clone https://github.com/wioletowa/yami-lite
cd yami-lite
./install.sh --desktop --privacy   # ядро и выбранные модули, в ~/.local/bin
```

Без флагов собирается только ядро. `./install.sh --all` — все модули, `--prefix DIR` — другая
папка, `--no-install` — только собрать. Без скрипта то же самое:
`cargo build --release --features desktop,privacy` (все — `--features full`).

Что делает скрипт после сборки:

- кладёт бинарник в `~/.local/bin` — заменой файла, так что работающий шелл не падает;
- ставит значок `yami-lite` и ярлык `yami-lite.desktop` в `~/.local/share`: из лаунчера
  `yami-lite` запускает шелл, а если он уже работает — открывает настройки, второй не стартует;
- запускает шелл в фоне: работающий перезапускается на месте (в игре или полноэкранном окне —
  нет, тогда `yami-lite restart --force`), не запущенный стартует через `setsid`, без терминала.

Автозапуск при входе — за niri (`spawn-at-startup` ниже), в его конфиг скрипт не пишет.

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

Что собрано — `yami-lite version` и настройки → «о шелле».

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
уходят в scratchpad (sway) или на спрятанный `special:yami` (Hyprland), «развернуть» у sway — на весь
экран. Автозапуск — `exec yami-lite` в конфиге sway или `exec-once = yami-lite` у Hyprland.

umbriel умеет почти всё, что и niri: обзор, цель трансляции (`screencast-set-*`), приватность окон.
Отличия:

- свёрнутое окно — родное свёрнутое umbriel (он сворачивает только плавающие: плитка на это время
  становится плавающей); свёрнутое клавишей umbriel бар тоже прячет
- «скрыть из трансляции» прячет приложение окна в фокусе (прицела, как у niri, нет); правило
  `block_capture` прячет окно и из снимков экрана
- кто показывает экран, umbriel не говорит — в подсказке «через портал»
- шелл пишет рядом с `~/.config/umbriel/config.toml` свои файлы и подключает их в
  `[include.optional]`: `yami-lite-colors.toml` (перекраска → umbriel), `yami-lite-cursor.toml`,
  `yami-lite-hidden.toml`; перед первой правкой config.toml — копия `config.toml.yami-bak`

Автозапуск — `autostart = ["yami-lite"]` в `[general]`, хоткеи — в `[keybinds]`:
`"Mod+D" = { action = "spawn yami-lite msg launcher", repeat = false }`.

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

Автозапуск — строка `yami-lite &` в `~/.config/labwc/autostart`.

В `~/.config/niri/config.kdl`:

```kdl
spawn-at-startup "yami-lite"

binds {
    Mod+S      { spawn "yami-lite" "msg" "settings"; }
    Mod+Escape { spawn "yami-lite" "msg" "power"; }
    Mod+L      { spawn "yami-lite" "msg" "lock"; }
}
```

С `--clipboard` — история буфера (`Mod+Shift+V`) и пауза записи, например перед паролями:

```kdl
binds {
    Mod+Shift+V      { spawn "yami-lite" "clipboard"; }
    Mod+Shift+Ctrl+V { spawn "yami-lite" "clipboard" "private"; }
}
```

История — в `~/.local/share/yami-lite/clipboard`; при первом запуске туда переносится история
Vortex (нужен `sqlite3`). Сам Vortex после этого не нужен: уберите его `spawn-at-startup` и бинд.

С `--snap` — скриншоты (нужен `wl-copy`; по желанию `tesseract`, `zbarimg`, `zenity` или `kdialog`):

```kdl
binds {
    Print      { spawn "yami-lite" "snap"; }            // область с разметкой
    Alt+Print  { spawn "yami-lite" "snap" "window"; }   // окно в фокусе с рамкой и тенью
    Ctrl+Print { spawn "yami-lite" "snap" "screen"; }   // монитор в фокусе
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
    match namespace="^yami-(wall|edge)$"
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
`yami-lite msg caffeine`.

Настройки → «шрифты и значки» → «размер шрифта» меняют основной текст интерфейса
от 12 до 20 логических пикселей (по умолчанию 16). Пример для командной строки —
`yami-lite config set fontSize 18`. У крупных часов и заголовков свои размеры.

Все команды: `yami-lite help`.

MIT, шрифты — OFL (`fonts/`).
