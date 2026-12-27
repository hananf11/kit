"""Multiple monitors. The test screen cannot plug one in yet, so these stop at that step."""

from pytest_bdd import given, scenarios, then, when

scenarios("features/monitors.feature")


@given("a desktop with one screen")
def one_screen(desktop):
    assert desktop.logged("ns=kit-bar")


@when("a second monitor is plugged in")
def plug():
    # To be replaced, with the compositor's support, by a second virtual screen.
    raise AssertionError("Kit cannot be given a second screen yet")


@when("I lock the screen")
@when("I open a terminal on the second screen")
@when("the second monitor is unplugged")
@then("both screens have a bar and a wallpaper")
@then("neither screen shows the desktop")
@then("the terminal is on the first screen")
def unreachable():
    raise AssertionError("not reachable until a second screen can be plugged in")
