"""Pinning app icons: they wait in the menu's Apps section until pinned to the bar."""

import time

from desktop import REPO, wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/tray_pins.feature")

ICON, BAR_END, MENU = "#FF00FF", "400x36+880+0", "290x560+990+36"
STATUS_BUTTON, APPS_ROW, SETTINGS_ROW = (1240, 14), (1060, 209), "200x40+995+200"
# The pin sits at the right end of an app's row.
PIN_X = 1236


def start_app(desktop):
    before = registered(desktop)
    desktop.kit_session(
        "spawn",
        str(REPO / "tests/e2e/fakes/tray-app"),
        str(desktop.fakes),
        str(desktop.dir / "quit-tray"),
    )
    wait("the app to register", lambda: registered(desktop) > before, 15)


def registered(desktop):
    if not desktop.fakes.exists():
        return 0
    return desktop.fakes.read_text().count("tray-app registered")


def on_bar(desktop):
    return desktop.pixels(ICON, BAR_END) > 150


def in_menu(desktop):
    return desktop.find(ICON, MENU, least=150)


def open_apps(desktop):
    if not in_menu(desktop):
        desktop.click(*APPS_ROW)
        time.sleep(0.5)
    return wait("the app in the menu", lambda: in_menu(desktop), 10)


@given("a desktop with an app that has a tray icon")
def app(desktop):
    start_app(desktop)


@given("the app is pinned")
def pinned(desktop):
    desktop.kit_trial("set", "status", "pinned", "kit-test")
    wait("the icon on the bar", lambda: on_bar(desktop), 10)


@given("six apps with tray icons")
def six(desktop):
    for _ in range(5):
        start_app(desktop)


@when("I open the status menu")
def open_menu(desktop):
    desktop.click(*STATUS_BUTTON)
    time.sleep(1)


@when("I pin the app")
@when("I unpin the app")
def toggle_pin(desktop):
    _, y = open_apps(desktop)
    desktop.click(PIN_X, y)
    time.sleep(1.5)


@when("I click its icon on the bar")
def click_bar(desktop):
    desktop.click(*wait("the icon", lambda: desktop.find(ICON, BAR_END, 150), 10))


@when("I click its icon in the apps section")
def click_menu(desktop):
    desktop.click(*open_apps(desktop))


@when("the app quits and starts again")
def restart(desktop):
    (desktop.dir / "quit-tray").touch()
    wait("the icon to go", lambda: not on_bar(desktop), 10)
    (desktop.dir / "quit-tray").unlink()
    start_app(desktop)


@then("its icon is not on the bar")
def off_bar(desktop):
    wait("an empty bar", lambda: desktop.pixels(ICON, BAR_END) == 0, 10)


@then("its icon is on the bar")
def shown_on_bar(desktop):
    wait("the icon on the bar", lambda: on_bar(desktop), 10)


@then("its icon is in the apps section, apart from the quick controls")
@then("its icon is still in the apps section")
def listed(desktop):
    open_apps(desktop)


@then("the app is told")
def told(desktop):
    wait("the click to arrive", lambda: desktop.asked("tray-app Activate"), 10)


@then("the apps section scrolls")
def scrolls(desktop):
    desktop.click(*APPS_ROW)
    time.sleep(1)
    before = desktop.screenshot()
    desktop.move(1100, 280)
    desktop.scroll(3)
    wait(
        "the rows to move",
        lambda: desktop.difference(before, desktop.screenshot(), MENU) > 200,
        10,
    )


@then("Settings is still on the screen")
def settings_shown(desktop):
    # Below the open section: six apps at full height would still fit, so the cap is what is seen.
    assert desktop.brightest("250x300+1000+300") > 0.5
