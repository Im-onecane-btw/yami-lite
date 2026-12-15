# home-manager модуль: пакет, декларативные настройки и (по желанию) автозапуск шелла.
# Настройки пишутся в ~/.config/hikari/settings.json — тот самый файл, который шелл
# перечитывает на лету. Пустой `settings` файл не трогает: шелл сам им управляет.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.hikari;
  json = pkgs.formats.json { };
  system = pkgs.stdenv.hostPlatform.system;
in
{
  options.programs.hikari = {
    enable = lib.mkEnableOption "пиксельный шелл hikari";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${system}.default;
      defaultText = lib.literalExpression "hikari.packages.\${pkgs.stdenv.hostPlatform.system}.default";
      description = ''
        Пакет hikari. Для не-niri компоновщика: `hikari.packages.''${system}.hikari-hyprland`
        или `hikari.override { compositor = "hyprland"; }`.
      '';
    };

    settings = lib.mkOption {
      type = json.type;
      default = { };
      example = lib.literalExpression ''
        {
          lang = "ru";
          palette = "ash";
          accent = "#5150b3";
          animations = true;
          barPosition = "top";
        }
      '';
      description = ''
        Содержимое `~/.config/hikari/settings.json` (ключи — camelCase, как в самом файле).
        Пустой атрибут — файл не создаётся, настройки живут в панели шелла. Заданный —
        становится источником истины: правки из панели затрутся при следующем
        `home-manager switch`.
      '';
    };

    autostart = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Запускать шелл службой `systemd --user` при входе в графический сеанс.
        Работает, если компоновщик экспортирует `WAYLAND_DISPLAY` в окружение юнита
        (niri, Hyprland с uwsm). Иначе автозапуск лучше прописать в конфиге компоновщика:
        `spawn-at-startup "hikari"` у niri, `exec-once = hikari` у Hyprland.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ];

    xdg.configFile."hikari/settings.json" = lib.mkIf (cfg.settings != { }) {
      source = json.generate "hikari-settings.json" cfg.settings;
    };

    systemd.user.services.hikari = lib.mkIf cfg.autostart {
      Unit = {
        Description = "hikari desktop shell";
        Documentation = [ "https://github.com/wioletowa/yami-lite" ];
        After = [ "graphical-session.target" ];
        PartOf = [ "graphical-session.target" ];
        ConditionEnvironment = "WAYLAND_DISPLAY";
      };
      Service = {
        ExecStart = "${cfg.package}/bin/hikari";
        Restart = "on-failure";
        RestartSec = 2;
      };
      Install.WantedBy = [ "graphical-session.target" ];
    };
  };
}
