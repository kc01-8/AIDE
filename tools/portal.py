#!/usr/bin/env python3
"""Stands in for the desktop's file dialog and runs a command: first it finds a file, then the user cancels, then it fails.

Asked for a folder, it always finds the one in PORTAL_FOLDER, and asked for several files, those in PORTAL_FILES, one on each line.

Usage: dbus-run-session tools/portal.py COMMAND...     Needs dbus-python and PyGObject.
"""
import os, subprocess, sys, threading
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName("org.freedesktop.portal.Desktop", bus)
loop, asked = GLib.MainLoop(), []


class Request(dbus.service.Object):
    @dbus.service.signal("org.freedesktop.portal.Request", signature="ua{sv}")
    def Response(self, code, found):
        pass


class Dialogs(dbus.service.Object):
    @dbus.service.method("org.freedesktop.portal.FileChooser", in_signature="ssa{sv}", out_signature="o", sender_keyword="who")
    def OpenFile(self, parent, title, options, who):
        place = f"/org/freedesktop/portal/desktop/request/{who[1:].replace('.', '_')}/{options['handle_token']}"
        if options.get("directory"):
            request = Request(bus, place)
            found = {"uris": dbus.Array(["file://" + os.environ["PORTAL_FOLDER"]], signature="s")}
            GLib.timeout_add(50, lambda: request.Response(0, found))
            return place
        if options.get("multiple"):
            request = Request(bus, place)
            found = {"uris": dbus.Array(["file://" + f.replace(" ", "%20") for f in os.environ["PORTAL_FILES"].split("\n")], signature="s")}
            GLib.timeout_add(50, lambda: request.Response(0, found))
            return place
        asked.append(options)
        if len(asked) > 2:
            raise dbus.DBusException("No dialog")
        assert options["filters"][0][1][0][1] == "image/png"
        request, first = Request(bus, place), len(asked) == 1
        found = {"uris": dbus.Array(["file:///tmp/a%20b.png"], signature="s")} if first else {}
        GLib.timeout_add(50, lambda: request.Response(0 if first else 1, found))
        return place


Dialogs(bus, "/org/freedesktop/portal/desktop")
code = []
threading.Thread(target=lambda: (code.append(subprocess.run(sys.argv[1:]).returncode), loop.quit())).start()
loop.run()
sys.exit(code[0])
