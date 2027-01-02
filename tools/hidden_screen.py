"""A hidden display with real key and mouse events, for the check scripts.

Needs Xvfb, ImageMagick and libXtst.
"""
import ctypes as C, os, subprocess, time


def display(name, size):
    """Starts one. Returns the server and the environment for programs that should use it."""
    # Without the bus, or the tray and notifications would be those of the real desktop.
    env = {k: v for k, v in os.environ.items() if k != "WAYLAND_DISPLAY"} | {"DISPLAY": name, "DBUS_SESSION_BUS_ADDRESS": "unix:path=/nonexistent"}
    server = subprocess.Popen(["Xvfb", name, "-screen", "0", size + "x24"], stderr=subprocess.DEVNULL)
    time.sleep(0.6)
    return server, env


X, T = C.CDLL("libX11.so.6"), C.CDLL("libXtst.so.6")
P, U, I = C.c_void_p, C.c_ulong, C.c_int
X.XOpenDisplay.restype, X.XDefaultRootWindow.restype, X.XStringToKeysym.restype = P, U, U
X.XDefaultRootWindow.argtypes, X.XSync.argtypes = [P], [P, I]
X.XKeysymToKeycode.argtypes, X.XSetInputFocus.argtypes = [P, U], [P, U, I, U]
X.XQueryTree.argtypes = [P, U, P, P, P, P]
X.XResizeWindow.argtypes = [P, U, C.c_uint, C.c_uint]
T.XTestFakeKeyEvent.argtypes = T.XTestFakeButtonEvent.argtypes = [P, C.c_uint, I, U]
T.XTestFakeMotionEvent.argtypes = [P, I, I, I, U]
# Focusing a window that is not shown is an error, and winit has one of those.
ignore = C.CFUNCTYPE(I, P, P)(lambda *_: 0)
X.XSetErrorHandler(ignore)


def sync(pause):
    X.XSync(d, 0)
    time.sleep(pause)


def start(env, *command):
    """Runs a program on the hidden display and gives it the keyboard."""
    global d
    app = subprocess.Popen(command, env=env)
    d = X.XOpenDisplay(env["DISPLAY"].encode())
    time.sleep(1.2)
    root, parent, kids, n = U(), U(), C.POINTER(U)(), C.c_uint()
    X.XQueryTree(d, X.XDefaultRootWindow(d), *map(C.byref, (root, parent, kids, n)))
    for i in range(n.value):
        X.XSetInputFocus(d, kids[i], 1, 0)
    sync(0.2)
    return app


class Shape(C.Structure):
    """What X says about a window."""
    _fields_ = [("place", I * 6), ("visual", P), ("root", U), ("more", I * 4), ("planes", U * 2), ("under", I), ("colors", U),
                ("installed", I), ("state", I), ("masks", C.c_long * 3), ("override", I), ("screen", P)]


def windows():
    """How many can be seen. Gives them the keyboard too, as a desktop does with a new one."""
    root, parent, kids, n = U(), U(), C.POINTER(U)(), C.c_uint()
    X.XGetWindowAttributes.argtypes = [P, U, P]
    X.XQueryTree(d, X.XDefaultRootWindow(d), *map(C.byref, (root, parent, kids, n)))
    seen = 0
    for i in range(n.value):
        shape = Shape()
        X.XGetWindowAttributes(d, kids[i], C.byref(shape))
        if shape.state == 2 and shape.place[2] > 100:
            seen += 1
            X.XSetInputFocus(d, kids[i], 1, 0)
    sync(0.2)
    return seen


def resize(width, height):
    """Gives every window this size, as dragging its corner would."""
    root, parent, kids, n = U(), U(), C.POINTER(U)(), C.c_uint()
    X.XQueryTree(d, X.XDefaultRootWindow(d), *map(C.byref, (root, parent, kids, n)))
    for i in range(n.value):
        X.XResizeWindow(d, kids[i], width, height)
    sync(0.8)


def size():
    """That of the largest window."""
    root, parent, kids, n = U(), U(), C.POINTER(U)(), C.c_uint()
    X.XGetWindowAttributes.argtypes = [P, U, P]
    X.XQueryTree(d, X.XDefaultRootWindow(d), *map(C.byref, (root, parent, kids, n)))
    found = [(0, 0)]
    for i in range(n.value):
        shape = Shape()
        X.XGetWindowAttributes(d, kids[i], C.byref(shape))
        found.append(tuple(shape.place[2:4]))
    return max(found)


def key(combo):
    codes = [X.XKeysymToKeycode(d, X.XStringToKeysym(k.encode())) for k in combo.split("+")]
    if 0 in codes:
        raise ValueError(f"no key for {combo!r}")
    for k in codes:
        T.XTestFakeKeyEvent(d, k, 1, 0)
    for k in reversed(codes):
        T.XTestFakeKeyEvent(d, k, 0, 0)
    sync(0.03)


def hold(name, down):
    T.XTestFakeKeyEvent(d, X.XKeysymToKeycode(d, X.XStringToKeysym(name.encode())), down, 0)
    sync(0.05)


def write(text):
    for c in text:
        key({" ": "space", "-": "minus", ".": "period", "/": "slash", "=": "equal", ">": "Shift_L+greater", "$": "Shift_L+dollar", ":": "Shift_L+colon", ";": "semicolon", "_": "Shift_L+underscore",
             "\n": "Return", ",": "comma"}.get(c, c))


def move(x, y):
    T.XTestFakeMotionEvent(d, 0, x, y, 0)
    sync(0.05)


def button(n, down):
    T.XTestFakeButtonEvent(d, n, down, 0)
    sync(0.05)


def focus_back():
    """Gives the keyboard to the windows again."""
    root, parent, kids, n = U(), U(), C.POINTER(U)(), C.c_uint()
    X.XQueryTree(d, X.XDefaultRootWindow(d), *map(C.byref, (root, parent, kids, n)))
    for i in range(n.value):
        X.XSetInputFocus(d, kids[i], 1, 0)
    sync(0.3)


def focus_away():
    """The user is in another window."""
    X.XSetInputFocus(d, X.XDefaultRootWindow(d), 1, 0)
    sync(0.2)


class Event(C.Structure):
    """The part of a client message that matters here, and room for any other event."""
    _fields_ = [("type", I), ("serial", U), ("sent", I), ("display", P), ("window", U), ("kind", U), ("format", I),
                ("data", C.c_long * 5), ("rest", C.c_char * 128)]


def listen():
    """Starts keeping what programs ask of the desktop, for `asked`."""
    X.XSelectInput.argtypes = [P, U, C.c_long]
    X.XCheckTypedEvent.argtypes = [P, I, P]
    X.XGetAtomName.argtypes, X.XGetAtomName.restype = [P, U], C.c_char_p
    X.XSelectInput(d, X.XDefaultRootWindow(d), 1 << 19)


def asked():
    """The requests since the last time: name and numbers."""
    sync(0.1)
    event, all = Event(), []
    while X.XCheckTypedEvent(d, 33, C.byref(event)):
        all.append((X.XGetAtomName(d, event.kind).decode(), list(event.data)))
    return all


def shot(env, name):
    time.sleep(0.4)
    subprocess.run(["import", "-window", "root", f"target/check-{name}.png"], env=env)
