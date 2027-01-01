import shutil
import time

from desktop import IDLE_SECONDS, REPO, wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/lock.feature")

PASSWORD_BOX = "360x56+460+648"
AVATAR, ERROR = "#F6B76B", "#E57373"

WAYS = {
    "pressing the shortcut": lambda d: d.press("KEY_LEFTALT", "KEY_L"),
    "leaving it idle": lambda d: None,
    "running kit lock": lambda d: d.kit("lock"),
}


def lock_screen_is_drawn(desktop):
    return desktop.pixels(AVATAR, "1280x800+0+0") > 2000


@given("a running desktop", target_fixture="before")
def running_desktop(desktop):
    return desktop.screenshot()


@when(parsers.parse("I lock it by {way}"))
def lock(desktop, way):
    WAYS[way](desktop)
    # A scenario with a broken lock screen checks for itself what happens next.
    if desktop.extra_env:
        return
    wait("the lock", lambda: desktop.logged("session locked"), IDLE_SECONDS + 15)
    wait("the lock screen", lambda: lock_screen_is_drawn(desktop))


@then("the desktop is hidden")
def hidden(desktop, before):
    assert desktop.difference(before, desktop.screenshot(), "1280x36+0+0") > 1000


@then("what I type shows in the password box")
def typing_shows(desktop):
    empty = desktop.screenshot()
    desktop.type("abc")
    wait(
        "dots",
        lambda: desktop.difference(empty, desktop.screenshot(), PASSWORD_BOX) > 50,
        10,
    )


@then("a wrong password does not unlock it")
def wrong_password(desktop):
    desktop.press("KEY_ENTER")
    wait("the error", lambda: desktop.pixels(ERROR, "1280x800+0+0") > 100)
    assert not desktop.logged("session unlocked")


@then("the right password brings the desktop back")
def right_password(desktop, before):
    desktop.press("KEY_ESC")
    desktop.type("password")
    desktop.press("KEY_ENTER")
    wait("the unlock", lambda: desktop.logged("session unlocked"))
    # The clock may have ticked, so a few pixels may differ.
    try:
        wait(
            "the desktop",
            lambda: desktop.difference(before, desktop.screenshot()) < 5000,
            10,
        )
    except AssertionError:
        shutil.copy(before, REPO / "target/before.png")
        raise


@when("the lock screen crashes")
def crash(desktop):
    desktop.crash_lock_screen()


@then("a new lock screen appears without unlocking")
def replaced(desktop):
    wait("a new lock screen", lambda: desktop.logged("session locked") == 2)
    wait("the lock screen", lambda: lock_screen_is_drawn(desktop))
    assert not desktop.logged("session unlocked")


@when("the first lock screen hangs")
def hangs(desktop):
    wait("the lock screen to start", lambda: desktop.logged("lock screen started"), 10)
    time.sleep(1)
    assert not desktop.logged("session locked")


@then("a working lock screen replaces it within the deadline")
def replaces(desktop):
    wait("it to be replaced", lambda: desktop.logged("did not lock in time"), 15)
    wait("the lock", lambda: desktop.logged("session locked"), 30)
    wait("the lock screen", lambda: lock_screen_is_drawn(desktop))
    assert not desktop.logged("session unlocked")
