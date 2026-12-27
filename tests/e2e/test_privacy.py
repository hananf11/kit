import subprocess
from pathlib import Path

import pytest
from desktop import wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/privacy.feature")

# The indicator's own colour, and the part of the bar it sits in.
COLOUR, PLACE = "#F2720C", "90x36+840+0"


@pytest.fixture
def apps():
    running = []
    yield running
    for app in running:
        app.kill()
        app.wait()


@given("a desktop where nothing is recording")
def quiet(desktop):
    assert desktop.pixels(COLOUR, PLACE) == 0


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
    wait("the indicator", lambda: desktop.pixels(COLOUR, PLACE) > 200, 15)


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
    wait("the indicator", lambda: desktop.pixels(COLOUR, PLACE) > 200, 15)
    desktop.press("KEY_LEFTALT", "KEY_L")
    wait("the lock", lambda: desktop.logged("locked"), 20)
    wait("the lock screen to draw", desktop.settled, 20)
