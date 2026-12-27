from desktop import REPO, wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/tray.feature")

ICON, RIGHT_OF_BAR = "#FF00FF", "400x36+880+0"


@given("a running desktop")
def running(desktop):
    assert desktop.logged("ns=kit-bar")
    # Only a pinned app's icon is on the bar.
    desktop.kit_trial("set", "status", "pinned", "kit-test")


@when("an app with a tray icon starts")
def start(desktop):
    # Spawned by the compositor, so it is on the desktop's own message bus.
    desktop.kit_session(
        "spawn",
        str(REPO / "tests/e2e/fakes/tray-app"),
        str(desktop.fakes),
        str(desktop.dir / "quit-tray"),
    )
    wait("the app to register", lambda: desktop.asked("tray-app registered"), 15)


@then("its icon is at the right of the bar")
def shown(desktop):
    wait("the icon", lambda: desktop.pixels(ICON, RIGHT_OF_BAR) > 150, 10)


@when("I click its icon")
def click(desktop):
    desktop.click(*desktop.find(ICON, RIGHT_OF_BAR, least=150))


@then("the app is told")
def told(desktop):
    wait("the click to arrive", lambda: desktop.asked("tray-app Activate"), 10)


@when("the app quits")
def quit_app(desktop):
    (desktop.dir / "quit-tray").touch()


@then("its icon is gone")
def gone(desktop):
    wait("the icon to go", lambda: desktop.pixels(ICON, RIGHT_OF_BAR) == 0, 10)
