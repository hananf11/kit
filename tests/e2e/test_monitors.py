"""Multiple monitors. The second one is pretend: the compositor cuts its window into two screens."""

import re
import socket

from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/monitors.feature")

# Each screen is half of the 1280x800 test screen.
HALF = 640
# The bar's clock, at the left of each screen, and a patch of wallpaper in its middle.
CLOCKS = ("200x28+0+0", "200x28+640+0")
WALLPAPERS = ("300x200+170+300", "300x200+810+300")
# The colour drawn where no part has put anything.
BARE = "#221F2B"
# The background of the dusk theme, which the cards are tinted with.
BARE_CARD = "#221F2B"
# A screen box that is not the main one: the theme's surface colour.
SURFACE = "#35303F"
# The dusk accent.
FILL = "#F6B76B"


def monitor(desktop, what, *width):
    with socket.socket(socket.AF_UNIX) as sock:
        sock.connect(str(desktop.run_dir / f"kit-{desktop.inner}.sock"))
        sock.sendall(("\0".join(["monitor", what, *width]) + "\n").encode())
        assert sock.recv(8) == b"ok\n"


def window(desktop):
    """Where the last window was put: left edge and width."""
    found = re.findall(r"window at (-?\d+),-?\d+ size (\d+)x\d+", desktop.text())
    return (int(found[-1][0]), int(found[-1][1])) if found else None


@given("a desktop with one screen")
def one_screen(desktop):
    assert desktop.logged("ns=kit-bar") == 1


@when("a second monitor is plugged in")
def plug(desktop):
    monitor(desktop, "plug")
    wait("a second bar", lambda: desktop.logged("ns=kit-bar") == 2, 30)
    wait("both screens to settle", desktop.settled, 30)


@when("the second monitor is unplugged")
def unplug(desktop):
    monitor(desktop, "unplug")
    wait("the screen to go", lambda: desktop.logged("screen removed"))


def open_terminal(desktop, x):
    desktop.move(x, 400)
    desktop.press("KEY_LEFTALT", "KEY_ENTER")
    wait("a window", lambda: window(desktop), 30)
    wait("it to settle", desktop.settled, 30)


@when("I open a terminal on the first screen")
def terminal_first(desktop):
    open_terminal(desktop, HALF // 2)
    assert window(desktop)[0] < HALF


@when("I open a terminal on the second screen")
def terminal_second(desktop):
    open_terminal(desktop, HALF + HALF // 2)
    assert window(desktop)[0] >= HALF


@when("I drag the terminal to the second screen")
def drag(desktop):
    x, width = window(desktop)
    y = int(re.findall(r"window at -?\d+,(-?\d+)", desktop.text())[-1]) + 14
    desktop.drag((x + width // 3, y), (HALF + 200, y + 60))


@when("I lock the screen")
def lock(desktop):
    desktop.kit("lock")
    for screen in (1, 2):
        wait(
            f"a lock on screen {screen}",
            lambda n=screen: desktop.logged(f"lock surface on screen {n}"),
            30,
        )
    wait("the locks to be drawn", desktop.settled, 30)


@then("both screens have a bar and a wallpaper")
def both_drawn(desktop):
    for clock, wallpaper in zip(CLOCKS, WALLPAPERS, strict=True):
        wait("a clock", lambda region=clock: desktop.brightest(region) > 0.7)
        assert desktop.pixels(BARE, wallpaper) < 300 * 200 // 10, (
            "bare screen instead of wallpaper"
        )


@then("neither screen shows the desktop")
def both_locked(desktop):
    for clock, wallpaper in zip(CLOCKS, WALLPAPERS, strict=True):
        assert desktop.brightest(clock) < 0.7, "the bar's clock is still showing"
        assert desktop.pixels(BARE, wallpaper) < 300 * 200 // 2, (
            "a screen has no lock screen on it"
        )


@then("the terminal is on the second screen")
def on_second(desktop):
    wait("the window to move", lambda: window(desktop)[0] >= HALF)


@then("the terminal is on the first screen")
def on_first(desktop):
    # The remaining screen has the whole test screen again, so the window is centred on it.
    wait("the window to move back", lambda: window(desktop)[0] < HALF)


# The middle of each screen, where its number goes.
MIDDLES = ("200x140+220+330", "200x140+860+330")


@when("I ask which screen is which", target_fixture="unnumbered")
def identify(desktop):
    before = desktop.screenshot()
    desktop.kit("identify")
    return before


@then("both screens show their number over everything, and see-through")
def numbered(desktop, unnumbered):
    wait("the numbers", lambda: desktop.logged("ns=kit-identify") == 2)

    # One picture for both, since the cards do not stay. Drawn over the window too.
    def both():
        shot = desktop.screenshot()
        # A see-through card changes little around it; the number is what must appear.
        return all(
            desktop.difference(unnumbered, shot, middle) > 1000 for middle in MIDDLES
        )

    wait("a card on each screen", both)
    # What is underneath shows through, so no patch is the card's plain colour.
    assert desktop.pixels(BARE_CARD, MIDDLES[1]) < 200 * 140 // 10, (
        "the card hides what is under it"
    )


@then("the numbers go away by themselves")
def gone(desktop, unnumbered):
    for middle in MIDDLES[1:]:
        wait(
            "the card to go",
            lambda region=middle: (
                desktop.difference(unnumbered, desktop.screenshot(), region) < 200
            ),
            10,
        )


@when("I make the second screen the main one")
def make_main(desktop):
    desktop.kit("main-screen", "second")
    wait("the choice", lambda: desktop.logged("main screen second"))


@when("I ask for the bar on the main screen only")
def bar_on_main(desktop):
    desktop.kit_trial("set", "bar", "main-only", "true")


@then("only the second screen has a bar")
def one_bar(desktop):
    wait("the first bar to go", lambda: desktop.brightest(CLOCKS[0]) < 0.7, 30)
    assert desktop.brightest(CLOCKS[1]) > 0.7


@then("the volume level shows on the second screen")
def volume(desktop):
    first, second = "260x48+190+656", "260x48+830+656"
    wait("the screens to settle", desktop.settled, 30)
    desktop.press("KEY_VOLUMEUP")
    # The filled part of its bar. The pop-up itself is see-through, so its colour is not fixed.
    wait("the level", lambda: desktop.pixels(FILL, second) > 100)
    assert desktop.pixels(FILL, first) == 0


@when("I move the second screen to the left of the first")
def move_left(desktop):
    desktop.kit("screen-place", "second", "-640", "0")
    wait("the move", lambda: desktop.logged("screen second moved"))


@then("the second screen's window is on the left")
def window_left(desktop):
    wait("the window to travel with its screen", lambda: window(desktop)[0] < HALF)


@when("I open the display settings")
def display_settings(desktop):
    desktop.press("KEY_LEFTALT", "KEY_S")
    wait("the settings window", lambda: window(desktop), 30)
    wait("it to settle", desktop.settled, 30)
    # The Display tab, wherever the window has opened.
    desktop.click(window(desktop)[0] + 44, 277)
    wait("the page", desktop.settled, 30)


@when("I drag the second screen to the left in settings")
def drag_in_settings(desktop):
    display_settings(desktop)
    box = desktop.find(SURFACE, "180x150+305+320", 500)
    desktop.drag(box, (box[0] - 120, box[1]))


@then("the second screen is on the left")
def second_left(desktop):
    wait("the move", lambda: desktop.logged("screen second moved"))
    desktop.kit("identify")
    places = desktop.dir / "trial" / "screens"
    wait("the places", places.exists)
    where = dict(line.split()[:2] for line in places.read_text().splitlines())
    assert int(where["second"]) < int(where["winit"])


@when("a smaller monitor is plugged in")
def plug_smaller(desktop):
    # A third of the test screen, so the first has twice its width.
    monitor(desktop, "plug", "427")
    wait("a second bar", lambda: desktop.logged("ns=kit-bar") == 2, 30)
    wait("both screens to settle", desktop.settled, 30)


@then("its box is about half the size of the first")
def smaller(desktop):
    # Where the two boxes are drawn: under the text, above the Identify button.
    left, top = window(desktop)[0], 344
    area = f"320x104+{left + 180}+{top}"
    small, main = desktop.pixels(SURFACE, area), desktop.pixels(FILL, area)
    assert small > 200, "the second screen's box is not drawn"
    assert 1.5 < main / small < 3, f"not sized by resolution: {main} against {small}"


# Below the clock's letters at 100%, where only a clock twice the size reaches.
UNDER_CLOCKS = ("300x8+0+30", "300x8+640+30")


@when("I make the second screen twice as large")
def double(desktop):
    for region in UNDER_CLOCKS:
        assert desktop.brightest(region) < 0.7
    desktop.kit("scale", "2", "second")
    wait("the scale", lambda: desktop.logged("scale 2.000 on second"))


@then("only the second screen's bar is taller")
def taller(desktop):
    first, second = UNDER_CLOCKS
    wait("the larger clock", lambda: desktop.brightest(second) > 0.7, 30)
    assert desktop.brightest(first) < 0.7


@then("the second screen keeps its scale when plugged in again")
def kept(desktop):
    monitor(desktop, "unplug")
    wait("the screen to go", lambda: desktop.logged("screen removed"))
    monitor(desktop, "plug")
    wait("the same scale", lambda: desktop.logged("scale 2.000 on second") == 2)


@then("the workspaces keep clear of the clock")
def clear(desktop):
    # The narrow screen starts here; its clock ends about 150 pixels in.
    start = 1280 - 427
    pill = desktop.find(FILL, f"427x36+{start}+0", 100)
    assert pill[0] - 17 > start + 150, (
        f"the current workspace is drawn over the clock at {pill}"
    )
