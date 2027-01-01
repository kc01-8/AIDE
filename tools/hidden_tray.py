"""A stand-in for the desktop's system tray on a bus of its own, for the check scripts.

Needs dbus-daemon and PyGObject.
"""
import subprocess, threading, time
from gi.repository import Gio, GLib

WATCHER = """<node><interface name="org.kde.StatusNotifierWatcher">
<method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
<method name="RegisterStatusNotifierHost"><arg type="s" direction="in"/></method>
<property name="RegisteredStatusNotifierItems" type="as" access="read"/>
<property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
<property name="ProtocolVersion" type="i" access="read"/>
<signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
</interface></node>"""
NAME, ITEM, MENU = "org.kde.StatusNotifierWatcher", "org.kde.StatusNotifierItem", "com.canonical.dbusmenu"


class Tray:
    def __init__(self, folder):
        self.address = f"unix:path={folder}/bus"
        self.server = subprocess.Popen(["dbus-daemon", "--session", "--nofork", f"--address={self.address}"])
        time.sleep(0.4)
        flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
        self.bus = Gio.DBusConnection.new_for_address_sync(self.address, flags, None, None)
        self.items = []
        interface = Gio.DBusNodeInfo.new_for_xml(WATCHER).interfaces[0]
        self.bus.register_object("/StatusNotifierWatcher", interface, self.asked, self.read, None)
        threading.Thread(target=GLib.MainLoop().run, daemon=True).start()

    def asked(self, bus, sender, path, interface, method, args, call):
        if method == "RegisterStatusNotifierItem":
            name = args.unpack()[0]
            self.items.append(sender if name.startswith("/") else name)
        call.return_value(None)

    def read(self, bus, sender, path, interface, name):
        return {"RegisteredStatusNotifierItems": GLib.Variant("as", self.items),
                "IsStatusNotifierHostRegistered": GLib.Variant("b", True), "ProtocolVersion": GLib.Variant("i", 0)}[name]

    def name(self, method, *args):
        self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", method,
                           GLib.Variant("(su)" if args else "(s)", (NAME, *args)), None, 0, 3000, None)

    def show(self):
        """The desktop has a tray from now on."""
        self.name("RequestName", 4)

    def hide(self):
        self.items.clear()
        self.name("ReleaseName")

    def call(self, interface, path, method, args=None):
        return self.bus.call_sync(self.items[-1], path, interface, method, args, None, 0, 3000, None).unpack()

    def get(self, name):
        return self.call("org.freedesktop.DBus.Properties", "/StatusNotifierItem", "Get", GLib.Variant("(ss)", (ITEM, name)))[0]

    def catch_notes(self):
        """Keeps the notifications that programs show: title, text and urgency. And the numbers of closed ones."""
        self.notes, self.closed = [], []
        text = """<node><interface name="org.freedesktop.Notifications"><method name="Notify"><arg type="s" direction="in"/>
<arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/>
<arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method></interface></node>"""

        def asked(bus, sender, path, interface, method, args, call):
            args = args.unpack()
            if method == "CloseNotification":
                self.closed.append(args[0])
                return call.return_value(None)
            self.notes.append((args[3], args[4], args[6].get("urgency")))
            call.return_value(GLib.Variant("(u)", (args[1] or len(self.notes),)))

        name = "org.freedesktop.Notifications"
        self.bus.register_object("/org/freedesktop/Notifications", Gio.DBusNodeInfo.new_for_xml(text).interfaces[0], asked, None, None)
        self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName",
                           GLib.Variant("(su)", (name, 4)), None, 0, 3000, None)

    def click_note(self, number):
        self.bus.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "ActionInvoked",
                             GLib.Variant("(us)", (number, "default")))

    def click(self):
        self.call(ITEM, "/StatusNotifierItem", "Activate", GLib.Variant("(ii)", (0, 0)))

    def menu(self):
        """The labels and their numbers."""
        layout = self.call(MENU, self.get("Menu"), "GetLayout", GLib.Variant("(iias)", (0, -1, [])))
        return {props["label"]: number for number, props, _ in layout[1][2] if "label" in props}

    def choose(self, label):
        args = GLib.Variant("(isvu)", (self.menu()[label], "clicked", GLib.Variant("i", 0), 0))
        try:
            self.call(MENU, self.get("Menu"), "Event", args)
        except GLib.Error as e:
            # AIDE can be gone before it answers.
            if label != "Quit" or not e.matches(Gio.dbus_error_quark(), Gio.DBusError.NO_REPLY):
                raise

    def stop(self):
        self.server.terminate()
        self.server.wait()
