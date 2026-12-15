{
  lib,
  rustPlatform,
  makeWrapper,
  pkg-config,
  libxkbcommon,
  wayland,
  pam,
  onnxruntime,
  wl-clipboard,
  curl,
  procps,
  util-linux,
  # компоновщик, под который собирается шелл (install.sh --sway, --hyprland, --umbriel, --labwc)
  compositor ? "niri",
  # модули install.sh: fan, wallhaven, desktop, recolor, privacy, weather, launcher, clipboard, snap
  features ? [
    "wallhaven"
    "desktop"
    "recolor"
    "launcher"
    "clipboard"
    "snap"
  ],
  # ещё программы в PATH шелла (tesseract, zbar, playerctl, nmcli…)
  extraRuntimeDeps ? [ ],
}:

let
  inherit (lib)
    optional
    optionalString
    makeBinPath
    makeLibraryPath
    ;

  compositors = [
    "niri"
    "sway"
    "hyprland"
    "umbriel"
    "labwc"
  ];

  # niri — сборка по умолчанию, остальные компоновщики включаются фичей
  compositorFeatures = optional (compositor != "niri") compositor;

  # приватность окон умеет только niri и umbriel: install.sh так же оставляет её им двоим
  knownFeatures =
    if compositor == "niri" || compositor == "umbriel" then
      features
    else
      lib.warn "hikari: dropping the 'privacy' feature — it needs niri or umbriel" (
        builtins.filter (f: f != "privacy") features
      );

  hasWeather = builtins.elem "weather" knownFeatures;

  runtimeDeps = [
    # wl-copy/wl-paste: история буфера и скриншоты
    wl-clipboard
    # wallhaven и курсы валют
    curl
    # pkill (перезапуск старого шелла)
    procps
    # setsid
    util-linux
  ] ++ optional hasWeather onnxruntime ++ extraRuntimeDeps;
in
assert lib.assertMsg (builtins.elem compositor compositors)
  "hikari: compositor must be one of ${lib.concatStringsSep ", " compositors}";
rustPlatform.buildRustPackage {
  pname = "hikari";
  version = (lib.importTOML ../Cargo.toml).package.version;

  src = ../.;
  cargoLock.lockFile = ../Cargo.lock;
  useFetchCargoVendor = true;

  buildFeatures = knownFeatures ++ compositorFeatures;

  nativeBuildInputs = [ makeWrapper pkg-config ];

  buildInputs = [
    libxkbcommon
    wayland
    # экран блокировки проверяет пароль через PAM
    pam
  ];

  # значок и ярлык — как install.sh: из лаунчера `hikari` запускает шелл или открывает настройки
  postInstall = ''
    install -Dm644 ${../assets/hikari.svg} $out/share/icons/hicolor/scalable/apps/hikari.svg
    install -Dm644 ${../assets/hikari.desktop} $out/share/applications/hikari.desktop
  '';

  # программы, которые шелл зовёт через PATH (wl-copy, curl…), — в обёртке,
  # чтобы `nix run` и `nix profile install` работали без ручной доустановки
  postFixup = ''
    wrapProgram $out/bin/hikari \
      --prefix PATH : ${makeBinPath runtimeDeps} \
      ${optionalString hasWeather "--prefix LD_LIBRARY_PATH : ${makeLibraryPath [ onnxruntime ]}"}
  '';

  meta = {
    description = "Pixel desktop shell for niri (and sway, Hyprland, umbriel, labwc) in a single binary";
    homepage = "https://github.com/wioletowa/yami-lite";
    license = lib.licenses.mit;
    mainProgram = "hikari";
    platforms = lib.platforms.linux;
  };
}
