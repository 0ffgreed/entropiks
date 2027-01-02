"""Inspect Entropiks on the host without starting or stopping an instance."""

import argparse
import os
import shlex
from pathlib import Path

import gi

gi.require_version("Flatpak", "1.0")
from gi.repository import Flatpak, Gio, GLib  # noqa: E402

APP = "io.github._0ffgreed.entropiks"
DESKTOP = f"{APP}.desktop"


def running_command(instance):
    # The sandbox child can be bwrap, with the app command after "--".
    try:
        raw = Path("/proc", str(instance.get_child_pid()), "cmdline").read_bytes()
    except OSError:
        return "unknown"
    args = os.fsdecode(raw).rstrip("\0").split("\0")
    for i, arg in enumerate(args):
        if Path(arg).name == "entropiks":
            return shlex.join(args[i:])
    return "unknown"


def session():
    flags = (
        Gio.DBusProxyFlags.DO_NOT_AUTO_START
        | Gio.DBusProxyFlags.DO_NOT_LOAD_PROPERTIES
        | Gio.DBusProxyFlags.DO_NOT_CONNECT_SIGNALS
    )
    try:
        app = Gio.DBusProxy.new_for_bus_sync(
            Gio.BusType.SESSION,
            flags,
            None,
            APP,
            "/" + APP.replace(".", "/"),
            "org.freedesktop.DBus.Introspectable",
            None,
        )
        if app.get_name_owner():
            app.set_default_timeout(3000)
            nodes = Gio.DBusNodeInfo.new_for_xml(app.Introspect()).nodes
            has_window = any(node.path == "window" for node in nodes)
            print("D-Bus owner:", APP, "window:", has_window)
    except GLib.Error as error:
        print("D-Bus state unknown:", APP, error)


def desktop():
    path = Path(GLib.get_user_config_dir(), "autostart", DESKTOP)
    if path.is_file():
        lines = path.read_text().splitlines()
        keys = (
            "Exec=",
            "Hidden=",
            "X-XDP-Autostart=",
            "X-GNOME-Autostart-enabled=",
        )
        print("Login:", path, *[line for line in lines if line.startswith(keys)])
    for app in Gio.AppInfo.get_all():
        if app.get_id() == DESKTOP and app.should_show():
            print("Launcher:", app.get_id(), app.get_commandline())
    schemas = Gio.SettingsSchemaSource.get_default()
    if schemas and schemas.lookup("org.gnome.shell", True):
        favorites = Gio.Settings.new("org.gnome.shell").get_strv("favorite-apps")
        if DESKTOP in favorites:
            print("Pinned:", DESKTOP, "index:", favorites.index(DESKTOP))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", nargs="?")
    args = parser.parse_args()
    bundle = None
    if args.bundle:
        try:
            bundle = Flatpak.BundleRef.new(Gio.File.new_for_path(args.bundle))
        except GLib.Error as error:
            raise SystemExit(f"Cannot inspect {args.bundle}: {error.message}") from None
        expected = f"app/{APP}/{Flatpak.get_default_arch()}/stable"
        if bundle.format_ref() != expected:
            raise SystemExit(f"Unexpected bundle. Expected {expected}.")
        print("Bundle:", expected, bundle.get_commit())

    installs = [Flatpak.Installation.new_user(None)]
    installs.extend(Flatpak.get_system_installations(None))
    for install in installs:
        scope = "user" if install.get_is_user() else f"system:{install.get_id()}"
        for ref in install.list_installed_refs_by_kind(Flatpak.RefKind.APP, None):
            if ref.get_name() == APP:
                print("Installed:", scope, ref.format_ref(), ref.get_commit())
                print("Origin:", ref.get_origin(), "location:", ref.get_deploy_dir())
                if bundle and bundle.format_ref() == ref.format_ref():
                    print("Matches bundle:", bundle.get_commit() == ref.get_commit())
    for instance in Flatpak.Instance.get_all():
        if instance.get_app() == APP and instance.is_running():
            print("Running:", instance.get_app(), running_command(instance))
            print("Commit:", instance.get_commit(), "instance:", instance.get_id())
            print("Path:", instance.get_info().get_string("Instance", "app-path"))
    desktop()
    session()


if __name__ == "__main__":
    main()
