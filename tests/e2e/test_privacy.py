import subprocess
from pathlib import Path

import pytest
from desktop import REPO, wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/privacy.feature")

# The indicator's own colour, and the part of the bar it sits in.
COLOUR, PLACE = "#F2730D", "400x36+860+0"


@pytest.fixture
def apps():
    running = []
    yield running
    for app in running:
        app.kill()
        app.wait()


# The status controls at the far right.
CONTROLS = "80x36+1200+0"
# Right of the workspaces at any scale, whose highlight is near the same orange.
BAR_END = "420x56+860+0"


@given("a desktop where nothing is recording", target_fixture="quiet_bar")
def quiet(desktop):
    assert desktop.pixels(COLOUR, PLACE) == 0
    return desktop.screenshot()


@when(parsers.parse("an app starts using the {device}"))
def start(desktop, apps, device):
    if device == "microphone":
        Path(f"{desktop.fakes}.recording").touch()
    else:
        camera = desktop.dir / "camera0"
        camera.touch()
        apps.append(subprocess.Popen(["tail", "-f", str(camera)], env=desktop.env))


@then("the recording indicator appears")
def shown(desktop):
    wait("the indicator", lambda: desktop.pixels(COLOUR, PLACE) > 30, 15)


@when("the app stops")
def stop(desktop, apps):
    Path(f"{desktop.fakes}.recording").unlink(missing_ok=True)
    for app in apps:
        app.kill()
        app.wait()


@then("the indicator goes after a few seconds")
def gone(desktop):
    wait("the indicator to go", lambda: desktop.pixels(COLOUR, PLACE) == 0, 20)


@when("I lock the screen while it records")
def lock(desktop):
    wait("the indicator", lambda: desktop.pixels(COLOUR, PLACE) > 30, 15)
    desktop.press("KEY_LEFTALT", "KEY_L")
    wait("the lock", lambda: desktop.logged("locked"), 20)
    wait("the lock screen to draw", desktop.settled, 20)


@then("the status controls stay where they are")
def still(desktop, quiet_bar):
    assert desktop.difference(quiet_bar, desktop.screenshot(), CONTROLS) == 0


def extent(shot, region):
    """(width, height, left, top) of the indicator's colour in a region, soft edges included."""
    mask = [
        "-crop",
        region,
        "+repage",
        "-fuzz",
        "12%",
        "-fill",
        "black",
        "+opaque",
        COLOUR,
    ]
    mask += ["-fill", "white", "-opaque", COLOUR, "-format", "%@", "info:"]
    box = subprocess.run(
        ["magick", shot, *mask], capture_output=True, text=True, check=True
    )
    return tuple(int(n) for n in box.stdout.replace("x", "+").split("+"))


@when("the screen is scaled to 150 percent")
def scale(desktop):
    desktop.kit_session("scale", "1.5")
    wait("the screen to settle", desktop.settled)


@then("the indicator grows with it and is not cut off")
def whole(desktop):
    # A whole microphone stands on a narrow stem; one with its lower part cut away ends wide.
    def on_its_stem():
        shot = str(desktop.screenshot())
        width, height, left, top = extent(shot, BAR_END)
        if height < 18:
            return False
        foot = f"{width}x2+{860 + left}+{top + height - 2}"
        return 0 < extent(shot, foot)[0] < width / 2

    wait("the whole icon", on_its_stem, 15)


@given("an app with a tray icon")
def tray(desktop):
    desktop.kit_trial("set", "status", "pinned", "kit-test")
    fake = str(REPO / "tests/e2e/fakes/tray-app")
    desktop.kit_session(
        "spawn", fake, str(desktop.fakes), str(desktop.dir / "quit-tray")
    )
    wait("the icon", lambda: desktop.pixels("#FF00FF", BAR_END) > 150, 15)


@then("there is a full gap between it and the app's icon")
def apart(desktop):
    def gap():
        shot = str(desktop.screenshot())
        width, _, left, _ = extent(shot, BAR_END)
        columns = ["-crop", BAR_END, "+repage", "-fill", "black", "+opaque", "#FF00FF"]
        columns += ["-fill", "white", "-opaque", "#FF00FF", "-format", "%@", "info:"]
        box = subprocess.run(
            ["magick", shot, *columns], capture_output=True, text=True, check=True
        )
        return int(box.stdout.split("+")[1]) - (left + width)

    wait("room between the two", lambda: gap() >= 12, 10)
