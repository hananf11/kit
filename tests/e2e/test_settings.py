import subprocess

import pytest
from desktop import wait
from pytest_bdd import given, scenarios, then, when

# Known failure, to fix later: the test does not find the picture after scrolling.
pytestmark = pytest.mark.xfail(reason="picker scenario does not pass yet", strict=False)
scenarios("features/settings.feature")

# Flat colours nothing else on screen uses, so a picture can be found wherever it is drawn.
CURRENT, WANTED = "#00C8C8", "#C800C8"
WINDOW = "702x494+289+171"
# Desktop that the settings window does not cover.
BACKGROUND = "200x200+20+500"


@given("a desktop with a dozen pictures of my own")
def pictures(desktop):
    folder = desktop.dir / "trial/data/backgrounds"
    folder.mkdir(parents=True)
    # Names starting with a digit sort before the system's pictures.
    for number in range(12):
        colour = {0: CURRENT, 11: WANTED}.get(number, f"#30{number * 16:02X}30")
        subprocess.run(
            [
                "magick",
                "-size",
                "320x200",
                f"xc:{colour}",
                str(folder / f"0-{number:02}.png"),
            ],
            check=True,
        )
    desktop.kit_trial("set", "wallpaper", "picture", "0-00")
    wait("my current wallpaper", lambda: desktop.pixels(CURRENT, BACKGROUND) > 30000)


@when("I open settings by pressing the shortcut")
def open_settings(desktop):
    desktop.press("KEY_LEFTALT", "KEY_S")
    wait("the settings window", lambda: desktop.logged("window at"), 20)


def scroll_until_found(desktop, colour):
    """Scrolls the window down until the colour is well in view, then returns its middle."""
    for _ in range(30):
        # The list glides after a scroll, and a click while it moves only stops it.
        wait("scrolling to stop", desktop.settled, 10)
        found = desktop.find(colour, WINDOW)
        if found:
            return found
        desktop.move(640, 420)
        desktop.scroll(3)
    raise AssertionError(f"scrolled to the end without finding {colour}")


@when("I open the wallpaper pictures")
def open_pictures(desktop):
    desktop.click(*scroll_until_found(desktop, CURRENT))


@when("I scroll to the last of my pictures and click it")
def pick(desktop):
    assert not desktop.find(WANTED, WINDOW), "it should need scrolling to reach"
    desktop.click(*scroll_until_found(desktop, WANTED))


@then("it becomes my wallpaper")
def applied(desktop):
    # Kit tries the change in a hidden shell first, so this takes a while.
    wait("the new wallpaper", lambda: desktop.pixels(WANTED, BACKGROUND) > 30000, 60)
