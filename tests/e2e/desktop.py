"""A whole Kit desktop on an invisible screen. Nothing here can see or touch the real one."""

import itertools
import json
import os
import shutil
import signal
import socket
import struct
import subprocess
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
IDLE_SECONDS = 20
WAYFIRE_CONFIG = """[core]
plugins = ipc stipc autostart place
xwayland = false
[autostart]
autostart_wf_shell = false
[output:HEADLESS-1]
mode = 1280x800
"""


def scroll_wheel(display, notches):
    """The wheel of a virtual mouse on the outer screen, spoken in the raw Wayland protocol."""

    def string(text):
        raw = text.encode() + b"\0"
        return struct.pack("<I", len(raw)) + raw + b"\0" * (-len(raw) % 4)

    with socket.socket(socket.AF_UNIX) as sock:
        sock.connect(str(display))

        def send(obj, opcode, payload=b""):
            sock.sendall(
                struct.pack("<II", obj, (8 + len(payload)) << 16 | opcode) + payload
            )

        # New objects must be numbered in order; 1 is the display.
        ids = itertools.count(2)

        def events():
            """Sends a sync and yields what arrives before its answer."""
            done = next(ids)
            send(1, 0, struct.pack("<I", done))
            while True:
                obj, word = struct.unpack("<II", sock.recv(8, socket.MSG_WAITALL))
                body = (
                    sock.recv((word >> 16) - 8, socket.MSG_WAITALL)
                    if word >> 16 > 8
                    else b""
                )
                if obj == done:
                    return
                yield obj, word & 0xFFFF, body

        registry = next(ids)
        send(1, 1, struct.pack("<I", registry))
        wanted = "zwlr_virtual_pointer_manager_v1"
        name = None
        for obj, opcode, body in events():
            if obj == registry and opcode == 0:
                number, length = struct.unpack_from("<II", body)
                if body[8 : 8 + length - 1].decode() == wanted:
                    name = number
        assert name is not None, "the outer screen has no virtual pointer"
        manager = next(ids)
        send(
            registry,
            0,
            struct.pack("<I", name) + string(wanted) + struct.pack("<II", 1, manager),
        )
        pointer = next(ids)
        send(manager, 0, struct.pack("<II", 0, pointer))  # on the default seat
        step = 1 if notches > 0 else -1
        for _ in range(abs(notches)):
            send(pointer, 5, struct.pack("<I", 0))  # it is a wheel
            send(
                pointer, 7, struct.pack("<IIii", 0, 0, step * 15 * 256, step)
            )  # one notch, vertical
            send(pointer, 4)
            list(events())
            time.sleep(0.03)


def wait(what, condition, seconds=30):
    """Polls until `condition` is truthy, so no test waits longer than it has to."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = condition()
        if value:
            return value
        time.sleep(0.2)
    raise AssertionError(f"timed out waiting for {what}")


class Desktop:
    def __init__(self, idle_seconds=0):
        # Set by a scenario that needs animations slowed; see conftest.py.
        self.motion_slow = None
        # More of the environment the desktop starts with, for a scenario that needs it.
        self.extra_env = {}
        self.idle_seconds = idle_seconds
        self.dir = Path(tempfile.mkdtemp(prefix="kit-e2e-"))
        self.run_dir = self.dir / "run"
        self.run_dir.mkdir(mode=0o700)
        self.home = self.dir / "home"
        self.home.mkdir()
        self.log = self.dir / "trial" / "compositor.log"
        self.processes = []
        cargo = Path.home()
        self.env = {
            "HOME": str(self.home),
            "XDG_RUNTIME_DIR": str(self.run_dir),
            "PATH": f"{cargo}/.cargo/bin:/usr/bin:/bin:{cargo}/.local/bin",
            "CARGO_HOME": os.environ.get("CARGO_HOME", f"{cargo}/.cargo"),
            "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", f"{cargo}/.rustup"),
            "LANG": "C.UTF-8",
            # The real fingerprint reader must stay out of reach.
            "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=/nonexistent",
        }
        if "KIT_TRY_SKIP_BUILD" in os.environ:
            self.env["KIT_TRY_SKIP_BUILD"] = "1"
        # Machines without a graphics card draw in software.
        if "LIBGL_ALWAYS_SOFTWARE" in os.environ:
            self.env |= {
                "LIBGL_ALWAYS_SOFTWARE": "1",
                "WLR_RENDERER_ALLOW_SOFTWARE": "1",
                "WLR_RENDERER": "pixman",
            }
        # kitty would announce its own updates, with a notification that covers what a test clicks.
        (self.home / ".config/kitty").mkdir(parents=True)
        (self.home / ".config/kitty/kitty.conf").write_text(
            "update_check_interval 0\nconfirm_os_window_close 0\n"
        )
        self.fakes = self.dir / "fakes.log"
        self.env["KIT_FAKES_LOG"] = str(self.fakes)
        self.env["PATH"] = f"{REPO}/tests/e2e/fakes:{self.env['PATH']}"
        # Stand-ins for logind, so no test reaches the real machine's sleep.
        self.env["KIT_SLEEP_WATCH"] = f"{REPO}/tests/e2e/fakes/sleep-watch"
        self.env["KIT_SLEEP_INHIBIT"] = f"{REPO}/tests/e2e/fakes/sleep-inhibit"
        # The real camera must not count: a file of this name stands in for one.
        self.env["KIT_CAMERA_PREFIX"] = str(self.dir / "camera")
        self.ipc = self.run_dir / "test.sock"
        self.inner = ""

    def start(self):
        config = self.dir / "outer.ini"
        config.write_text(WAYFIRE_CONFIG)
        self._spawn(
            ["wayfire", "-c", str(config)],
            "outer.log",
            WLR_BACKENDS="headless",
            WLR_LIBINPUT_NO_DEVICES="1",
            _WAYFIRE_SOCKET=str(self.ipc),
        )
        wait("the outer screen", lambda: (self.run_dir / "wayland-1").exists())
        self._spawn(
            [str(REPO / "scripts/try")],
            "try.log",
            WAYLAND_DISPLAY="wayland-1",
            KIT_TRY_DIR=str(self.dir / "trial"),
            KIT_IDLE_LOCK_SECS=str(self.idle_seconds),
            KIT_LOG_POINTER="1",
            **self.extra_env,
            # A test may slow animations to sample their middle; nothing else leaks in.
            **({"KIT_MOTION_SLOW": self.motion_slow} if self.motion_slow else {}),
        )
        wait(
            "the desktop",
            lambda: self.logged("ns=quickshell") and self.logged("ns=kit-bar"),
            180,
        )
        self.inner = self.text().split("listening on ")[1].split()[0]
        wait("the bar to be drawn", lambda: self.brightest("400x36+440+0") > 0.7)
        # Tests compare against the first screenshot, so the wallpaper must have finished loading.
        wait("the screen to settle", self.settled)

    def settled(self):
        first = self.screenshot()
        time.sleep(0.5)
        return self.difference(first, self.screenshot()) == 0

    def _spawn(self, command, log, **env):
        with open(self.dir / log, "wb") as out:
            self.processes.append(
                subprocess.Popen(
                    command,
                    cwd=REPO,
                    env=self.env | env,
                    stdout=out,
                    stderr=out,
                    start_new_session=True,
                )
            )

    def stop(self):
        for process in reversed(self.processes):
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()
        # Anything that left its process group still carries our runtime folder.
        marker = f"XDG_RUNTIME_DIR={self.run_dir}".encode()
        for proc in Path("/proc").glob("[0-9]*"):
            try:
                if marker in (proc / "environ").read_bytes().split(b"\0"):
                    os.kill(int(proc.name), signal.SIGKILL)
            except (OSError, ProcessLookupError):
                pass
        shutil.rmtree(self.dir, ignore_errors=True)

    def keep(self, folder):
        """Saves what is needed to see why a test failed."""
        folder.mkdir(parents=True, exist_ok=True)
        if (self.run_dir / "wayland-1").exists():
            self.screenshot(folder / "screen.png")
        for log in [*self.dir.glob("*.log"), self.log]:
            if log.exists():
                shutil.copy(log, folder / log.name)

    # --- what the tests look at ---

    def text(self):
        return self.log.read_text(errors="replace") if self.log.exists() else ""

    def asked(self, needle):
        """Whether Kit has run a system tool in this way."""
        return self.fakes.exists() and needle in self.fakes.read_text()

    def logged(self, needle):
        return self.text().count(needle)

    def screenshot(self, path=None):
        path = path or self.dir / f"shot-{time.monotonic_ns()}.png"
        subprocess.run(
            ["grim", str(path)],
            env=self.env | {"WAYLAND_DISPLAY": "wayland-1"},
            check=True,
            timeout=20,
        )
        return path

    def pixels(self, colour, region):
        """How many pixels of exactly this colour are in the region of the screen now."""
        histogram = subprocess.run(
            [
                "magick",
                str(self.screenshot()),
                "-crop",
                region,
                "+repage",
                "-format",
                "%c",
                "histogram:info:-",
            ],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return sum(
            int(line.split(":")[0])
            for line in histogram.splitlines()
            if colour in line.upper()
        )

    def brightest(self, region):
        """The lightest value in the region, 0 to 1: finds text whatever its exact colour."""
        result = subprocess.run(
            [
                "magick",
                str(self.screenshot()),
                "-crop",
                region,
                "+repage",
                "-colorspace",
                "gray",
                "-format",
                "%[fx:maxima]",
                "info:",
            ],
            capture_output=True,
            text=True,
            check=True,
        )
        return float(result.stdout)

    def difference(self, a, b, region="1280x800+0+0"):
        """Number of pixels that differ between two screenshots."""
        result = subprocess.run(  # exits 1 when the pictures differ
            check=False,
            args=[
                "magick",
                "compare",
                "-metric",
                "AE",
                "-fuzz",
                "2%",
                f"{a}[{region}]",
                f"{b}[{region}]",
                "null:",
            ],
            capture_output=True,
            text=True,
        )
        return float(result.stderr.split()[0])

    # --- what the tests do ---

    def _call(self, method, data):
        message = json.dumps({"method": method, "data": data}).encode()
        with socket.socket(socket.AF_UNIX) as sock:
            sock.connect(str(self.ipc))
            sock.sendall(struct.pack("<I", len(message)) + message)
            length = struct.unpack("<I", sock.recv(4, socket.MSG_WAITALL))[0]
            reply = json.loads(sock.recv(length, socket.MSG_WAITALL))
        assert "error" not in reply, reply

    def _key(self, key, down):
        self._call("stipc/feed_key", {"key": key, "state": down})
        time.sleep(0.03)

    def press(self, *keys):
        for key in keys:
            self._key(key, True)
        for key in reversed(keys):
            self._key(key, False)

    def type(self, text):
        for letter in text:
            self.press(f"KEY_{letter.upper()}")
            time.sleep(0.05)

    def kit(self, *args):
        subprocess.run(
            [str(REPO / "target/debug/kit"), *args],
            env=self.env | {"WAYLAND_DISPLAY": self.inner},
            check=True,
            timeout=20,
        )

    def move(self, x, y):
        # The first motion after entering a window only says where the pointer is, so move twice.
        for point in (x - 4, y - 4), (x, y):
            self._call("stipc/move_cursor", {"x": point[0], "y": point[1]})
            time.sleep(0.1)

    def click(self, x, y):
        self.move(x, y)
        for mode in ("press", "release"):
            self._call("stipc/feed_button", {"combo": "BTN_LEFT", "mode": mode})
            time.sleep(0.1)

    def drag(self, start, end, release=True):
        self.move(*start)
        self._call("stipc/feed_button", {"combo": "BTN_LEFT", "mode": "press"})
        time.sleep(0.2)
        for step in range(1, 9):
            x, y = (a + (b - a) * step // 8 for a, b in zip(start, end))
            self._call("stipc/move_cursor", {"x": x, "y": y})
            time.sleep(0.05)
        if release:
            self.release()

    def release(self):
        self._call("stipc/feed_button", {"combo": "BTN_LEFT", "mode": "release"})
        time.sleep(0.3)

    def scroll(self, notches):
        """Turns a mouse wheel where the pointer is; positive scrolls down."""
        scroll_wheel(self.run_dir / "wayland-1", notches)
        time.sleep(0.5)

    def kit_trial(self, *args):
        """`kit` against the desktop's own data, as its settings window runs it."""
        trial = self.dir / "trial"
        subprocess.run(
            [str(REPO / "target/debug/kit"), *args],
            env=self.env
            | {
                "XDG_DATA_HOME": str(trial / "data"),
                "XDG_CONFIG_HOME": str(trial / "config"),
            },
            check=True,
            timeout=60,
        )

    def kit_session(self, *args):
        """`kit` talking to the running desktop, as a terminal inside it would."""
        subprocess.run(
            [str(REPO / "target/debug/kit"), *args],
            env=self.env | {"WAYLAND_DISPLAY": self.inner},
            check=True,
            timeout=30,
        )

    def find(self, colour, region, least=3000):
        """The middle of a patch of this colour in the region, if a decent size of it shows."""
        _width, _height, left, top = (
            int(n) for n in region.replace("x", "+").split("+")
        )
        mask = [
            "-crop",
            region,
            "+repage",
            "-fill",
            "black",
            "+opaque",
            colour,
            "-fill",
            "white",
            "-opaque",
            colour,
        ]
        if self.pixels(colour, region) < least:
            return None
        box = subprocess.run(
            ["magick", str(self.screenshot()), *mask, "-format", "%@", "info:"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        w, h, x, y = (int(n) for n in box.replace("x", "+").split("+"))
        return left + x + w // 2, top + y + h // 2

    def crash_lock_screen(self):
        subprocess.run(
            ["pkill", "-KILL", "-f", f"quickshell -p {self.run_dir}/kit-lock"],
            check=True,
        )
