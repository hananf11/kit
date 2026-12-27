"""Pinning app icons. Kit cannot do this yet, so the steps past the app's start are not written."""

from desktop import REPO, wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/tray_pins.feature")


def unbuilt():
    raise AssertionError("Kit has no apps section or pinning yet")


@given("a desktop with an app that has a tray icon")
def app(desktop):
    desktop.kit_session(
        "spawn",
        str(REPO / "tests/e2e/fakes/tray-app"),
        str(desktop.fakes),
        str(desktop.dir / "quit-tray"),
    )
    wait("the app to register", lambda: desktop.asked("tray-app registered"), 15)


@given("the app is pinned")
@given("six apps with tray icons")
@when("I open the status menu")
@when("I pin the app")
@when("I unpin the app")
@when("I click its icon on the bar")
@when("I click its icon in the apps section")
@when("the app quits and starts again")
@then("its icon is not on the bar")
@then("its icon is on the bar")
@then("its icon is in the apps section, apart from the quick controls")
@then("its icon is still in the apps section")
@then("the app is told")
@then("the apps section scrolls")
@then("Settings is still on the screen")
def missing():
    unbuilt()
