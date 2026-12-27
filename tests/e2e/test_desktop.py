import subprocess

from desktop import wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/desktop.feature")

MIDDLE = "600x300+340+200"
CORNER = "360x120+910+670"


@given("a running desktop", target_fixture="empty")
def running(desktop):
    return desktop.screenshot()


@given("a desktop with a terminal open", target_fixture="empty")
def terminal(desktop):
    empty = desktop.screenshot()
    desktop.press("KEY_LEFTALT", "KEY_ENTER")
    wait(
        "the terminal",
        lambda: desktop.difference(empty, desktop.screenshot(), MIDDLE) > 50000,
    )
    return empty


@when(parsers.parse("I press Alt and {number:d}"))
def switch(desktop, number):
    desktop.press("KEY_LEFTALT", f"KEY_{number}")


@then("the terminal is out of sight")
def gone(desktop, empty):
    wait(
        "an empty workspace",
        lambda: desktop.difference(empty, desktop.screenshot(), MIDDLE) < 5000,
    )


@then("the terminal is back")
def back(desktop, empty):
    wait(
        "the terminal",
        lambda: desktop.difference(empty, desktop.screenshot(), MIDDLE) > 50000,
    )


@when(parsers.parse('I open the action menu and choose "{words}"'))
def choose(desktop, words):
    desktop.press("KEY_LEFTALT", "KEY_SPACE")
    wait("the menu", lambda: desktop.logged("ns=kit-menu"))
    wait("the menu to draw", desktop.settled)
    desktop.type(words)
    desktop.press("KEY_ENTER")


@then("the screen locks")
def locked(desktop):
    wait("the lock", lambda: desktop.logged("session locked"))


@when("an app sends a notification")
def notify(desktop):
    desktop.kit("spawn", "notify-send", "Build finished", "All tests passed")


@then("it shows at the bottom right")
def shown(desktop, empty):
    wait(
        "the notification",
        lambda: desktop.difference(empty, desktop.screenshot(), CORNER) > 10000,
    )


def frames(desktop):
    """Where the compositor has put the window, each time it moved: (x, y) in logical pixels."""
    lines = [line for line in desktop.text().splitlines() if "window at " in line]
    return [
        tuple(int(n) for n in line.split("window at ")[1].split()[0].split(","))
        for line in lines
    ]


@given(
    parsers.parse("a desktop with a window open at {percent:d} percent"),
    target_fixture="window",
)
def window_at(desktop, percent):
    factor = percent / 100
    desktop.kit("scale", str(factor))
    desktop.press("KEY_LEFTALT", "KEY_ENTER")
    wait("the window", lambda: frames(desktop))
    wait("the window to draw", desktop.settled)
    _x, y = frames(desktop)[-1]
    # The middle of its title bar, in screen pixels.
    return {"title": (640, int((y + 14) * factor))}


@when("I drag the window to the top of the screen")
def drag_up(desktop, window):
    desktop.drag(window["title"], (640, 3))


@then("it stops below the bar")
def below(desktop):
    wait("the drag to end", lambda: desktop.logged("grab end"))
    # The bar is 30 logical pixels tall at any scale.
    assert frames(desktop)[-1][1] == 30, frames(desktop)


@then("the window eased in")
def eased(desktop):
    wait("the animation", lambda: desktop.logged("animate open"))


@when("I turn animations off")
def still(desktop):
    desktop.kit_trial("set", "motion", "animations", "false")
    wait("the compositor to hear", lambda: desktop.logged("animations off"), 10)


@when("I snap the window left")
def snap(desktop):
    desktop.press("KEY_LEFTALT", "KEY_LEFT")
    wait("the window to move", lambda: frames(desktop)[-1][0] == 0)


@then("nothing was animated")
def unmoved(desktop):
    assert not desktop.logged("animate move")


@when("I drag the window a little to the right")
def drag_right(desktop, window):
    x, y = window["title"]
    desktop.drag((x, y), (x + 80, y + 40))
    wait("the drag to end", lambda: desktop.logged("grab end"))


WORKSPACE_ROW = "300x30+500+0"


def pill_left(path):
    # Where the indicator starts in the workspace row: the first column that is mostly accent
    # colour. The harness already reads pixels with ImageMagick, so this does too.
    out = subprocess.run(
        ["magick", str(path), "-crop", WORKSPACE_ROW, "+repage", "txt:-"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    columns = {}
    for line in out.splitlines()[1:]:
        # Each line is "x,y: (r,g,b) #RRGGBB ...".
        position, _, rest = line.partition(": ")
        if "srgb(" not in rest:
            continue
        x = int(position.split(",")[0])
        # The sRGB triple is 8-bit; the hex that follows it is 16-bit per channel.
        r, g, b = (
            int(v) for v in rest.split("srgb(", 1)[1].split(")", 1)[0].split(",")
        )
        if r > 220 and 160 < g < 200 and b < 130:
            columns[x] = columns.get(x, 0) + 1
    xs = sorted(x for x, n in columns.items() if n >= 10)
    return 500 + xs[0] if xs else None


@given("a desktop with the animations slowed down", target_fixture="slowed")
def slowed(desktop):
    return desktop.screenshot()


@when("I switch to workspace 2", target_fixture="frames")
def switch_two(desktop, slowed):
    time_frames = []
    desktop.kit_session("workspace", "2")
    for i in range(10):
        time_frames.append(str(desktop.screenshot(f"target/test/glide-{i}.png")))
    return time_frames


@then("the indicator passes between workspace 1 and workspace 2")
def passes_between(frames):
    lefts = [pill_left(p) for p in frames]
    lefts = [x for x in lefts if x is not None]
    first, last = lefts[0], lefts[-1]
    assert last > first, f"indicator did not move: {lefts}"
    assert any(first < x < last for x in lefts), (
        f"indicator jumped without passing between: {lefts}"
    )
