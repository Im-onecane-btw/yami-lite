# NixOS-модуль: системная установка шелла и включение компоновщика, под который он собран.
# Пользовательские настройки (settings.json) и автозапуск — в home-manager модуле
# (homeManagerModules.default): файл лежит в ~/.config/hikari и принадлежит пользователю.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.hikari;
  system = pkgs.stdenv.hostPlatform.system;
in
{
  options.programs.hikari = {
    enable = lib.mkEnableOption "пиксельный шелл hikari";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${system}.default.override { compositor = cfg.compositor; };
      defaultText = lib.literalExpression "hikari.packages.\${pkgs.stdenv.hostPlatform.system}.default";
      description = ''
        Пакет hikari. По умолчанию собирается под выбранный `programs.hikari.compositor`;
        можно подставить свой (`overlays.default` + `hikari.override { features = [ … ]; }`).
      '';
    };

    compositor = lib.mkOption {
      type = lib.types.enum [
        "niri"
        "hyprland"
        "sway"
        "umbriel"
        "labwc"
      ];
      default = "niri";
      description = ''
        Компоновщик, с которым работает шелл. Для niri, Hyprland и sway заодно включается
        их NixOS-модуль (`programs.niri`, `programs.hyprland`, `programs.sway`); umbriel и
        labwc в nixpkgs модулей не имеют — они только задают сборку пакета.
      '';
    };

    extraPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = [ ];
      example = lib.literalExpression "with pkgs; [ tesseract zbar playerctl ]";
      description = ''
        Программы, которые шелл зовёт через PATH: распознавание текста и QR в скриншотах,
        управление плеером, nmcli и прочее. wl-clipboard, curl, procps и util-linux уже
        в обёртке пакета.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ cfg.package ] ++ cfg.extraPackages;

    programs.niri.enable = lib.mkIf (cfg.compositor == "niri") true;
    programs.hyprland.enable = lib.mkIf (cfg.compositor == "hyprland") true;
    programs.sway.enable = lib.mkIf (cfg.compositor == "sway") true;
  };
}
