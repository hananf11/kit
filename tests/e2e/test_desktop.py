from desktop import wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/desktop.feature")

MIDDLE = "600x300+340+200"
TOP_RIGHT = "360x120+910+44"


@given("a running desktop", target_fixture="empty")
def running(desktop):
    return desktop.screenshot()


@given("a desktop with a terminal open", target_fixture="empty")
def terminal(desktop):
    empty = desktop.screenshot()
    desktop.press("KEY_LEFTALT", "KEY_ENTER")
    wait("the terminal", lambda: desktop.difference(empty, desktop.screenshot(), MIDDLE) > 50000)
    return empty


@when(parsers.parse("I press Alt and {number:d}"))
def switch(desktop, number):
    desktop.press("KEY_LEFTALT", f"KEY_{number}")


@then("the terminal is out of sight")
def gone(desktop, empty):
    wait("an empty workspace", lambda: desktop.difference(empty, desktop.screenshot(), MIDDLE) < 5000)


@then("the terminal is back")
def back(desktop, empty):
    wait("the terminal", lambda: desktop.difference(empty, desktop.screenshot(), MIDDLE) > 50000)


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


@then("it shows at the top right")
def shown(desktop, empty):
    wait("the notification", lambda: desktop.difference(empty, desktop.screenshot(), TOP_RIGHT) > 10000)
