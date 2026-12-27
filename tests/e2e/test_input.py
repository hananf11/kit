import subprocess

from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/input.feature")


@given("a desktop with a terminal to close")
def terminal(desktop):
    desktop.press("KEY_LEFTALT", "KEY_ENTER")
    wait("the terminal", lambda: desktop.logged("window at"))
    wait("it to draw", desktop.settled)


@when("I choose the French keyboard layout")
def french(desktop):
    desktop.kit_session("input", "layout", "fr")


@when("I press Alt and the key that is Q in French")
def close(desktop):
    # Where A is on a US keyboard.
    desktop.press("KEY_LEFTALT", "KEY_A")


@then("the terminal closes")
def closed(desktop):
    wait("the window to go", lambda: desktop.logged("toplevel destroyed"), 10)


@when("I ask for a layout that does not exist", target_fixture="refused")
def nonsense(desktop):
    try:
        desktop.kit_session("input", "layout", "zzzz")
    except subprocess.CalledProcessError:
        return True
    return False


@then("Kit says no and keeps the old one")
def unchanged(desktop, refused):
    assert refused
    desktop.press("KEY_LEFTALT", "KEY_Q")
    wait("the window to go", lambda: desktop.logged("toplevel destroyed"), 10)


@when("I turn tapping off and slow the key repeat")
def change(desktop):
    desktop.kit_session("input", "tap", "off")
    desktop.kit_session("input", "repeat-rate", "15")


@then("Kit has saved both")
def remembered(desktop):
    saved = next(desktop.dir.rglob("kit/input")).read_text()
    assert "tap off" in saved
    assert "repeat-rate 15" in saved


@given("a desktop with settings open on the keyboard page")
def page(desktop):
    desktop.press("KEY_LEFTALT", "KEY_S")
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    wait("it to draw", desktop.settled)
    desktop.click(350, 378)
    wait("the page", desktop.settled)


@when("I click the French layout")
def click_french(desktop):
    desktop.click(791, 319)


@then("the compositor uses the French layout")
def applied(desktop):
    wait("the layout", lambda: desktop.logged("input layout fr"), 15)
