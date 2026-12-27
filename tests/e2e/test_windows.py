import time

from desktop import wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/windows.feature")

LEFT_HALF = "300x200+20+300"


def frame(desktop):
    """The focused window's (x, y, width, height), as last placed."""
    lines = [line for line in desktop.text().splitlines() if "window at " in line]
    if not lines:
        return None
    place, _, size = lines[-1].split("window at ")[1].split()
    return tuple(int(n) for n in (*place.split(","), *size.split("x")))


def title(desktop):
    x, y, width, _ = frame(desktop)
    return x + width // 2 - 60, y + 14


@given("a desktop with a window", target_fixture="seen")
def window(desktop):
    empty = desktop.screenshot()
    desktop.move(640, 400)
    desktop.press("KEY_LEFTALT", "KEY_ENTER")
    wait("the window", lambda: frame(desktop))
    wait("the window to draw", desktop.settled)
    return {"empty": empty}


@then(parsers.parse("the window is at {x:d},{y:d} sized {width:d}x{height:d}"))
def placed(desktop, x, y, width, height):
    wait("the window to be there", lambda: frame(desktop) == (x, y, width, height), 10)


EDGES = {
    "left edge": (2, 400),
    "right edge": (1277, 400),
    "top edge": (640, 40),
    "middle": (640, 300),
}


@when(parsers.parse("I drag the window to the {edge}"))
def drag(desktop, edge):
    wait("the window to stop moving", desktop.settled)
    desktop.drag(title(desktop), EDGES[edge])


@when("I hold the window against the left edge")
def hold(desktop, seen):
    seen["before"] = desktop.screenshot()
    desktop.drag(title(desktop), EDGES["left edge"], release=False)


@then("the left half is highlighted")
def highlighted(desktop, seen):
    wait(
        "the preview",
        lambda: (
            desktop.difference(seen["before"], desktop.screenshot(), LEFT_HALF) > 3000
        ),
        10,
    )


@when("I let go")
def let_go(desktop):
    desktop.release()


@then(parsers.parse("the window is {width:d}x{height:d} again"))
def sized(desktop, width, height):
    wait("its own size", lambda: frame(desktop)[2:] == (width, height), 10)


@when("I click the maximise button")
def maximise(desktop):
    wait("the window to stop moving", desktop.settled)
    x, y, width, _ = frame(desktop)
    desktop.click(x + width - 48, y + 14)
    time.sleep(0.5)


@when(parsers.parse("I move the window to workspace {number:d} and follow it"))
def move_and_follow(desktop, number):
    desktop.press("KEY_LEFTALT", "KEY_LEFTSHIFT", f"KEY_{number}")
    time.sleep(0.5)
    desktop.press("KEY_LEFTALT", f"KEY_{number}")


@then("the screen shows the window")
def shows(desktop, seen):
    wait(
        "the window",
        lambda: (
            desktop.difference(seen["empty"], desktop.screenshot(), "300x200+800+300")
            > 3000
        ),
        10,
    )


@then("the app under the pointer has it")
def pointed(desktop):
    # Without a pointer of its own the app would show no cursor request at all.
    wait(
        "the app to set its cursor",
        lambda: desktop.logged("kit-compositor: cursor "),
        10,
    )


# Just short of the edges that snap, held from the far end of the title bar to push the window out.
FAR = {"bottom": (640, 799), "bottom left": (20, 799), "bottom right": (1260, 799)}


@when(parsers.parse("I drag the window far past the {edge}"))
def drag_away(desktop, edge):
    wait("the window to stop moving", desktop.settled)
    x, y, width, _ = frame(desktop)
    # Held near the end of the title bar away from the edge, the rest of it goes over the edge.
    grip = x + width - 100 if "left" in edge else x + 20
    desktop.drag((grip, y + 14), FAR[edge])


@then("its whole title bar is still on the screen")
def reachable(desktop):
    def inside():
        x, y, width, _ = frame(desktop)
        return x >= 0 and x + width <= 1280 and 30 <= y <= 800 - 28

    wait("the title bar to be on screen", inside, 10)
