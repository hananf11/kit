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


@given("a desktop with settings open on the touchpad page")
def touchpad_page(desktop):
    desktop.press("KEY_LEFTALT", "KEY_S")
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    wait("it to draw", desktop.settled)
    desktop.click(350, 378)
    wait("the keyboard page", desktop.settled)
    desktop.click(350, 378 + 30)
    wait("the touchpad page", desktop.settled)


@when("I click the tap to click switch")
def click_tap(desktop):
    desktop.click(483, 287)
    wait("the save", desktop.settled)
    # Move the pointer off the switch, or its white glyph would read as the switch being on.
    desktop.move(1000, 600)
    wait("the pointer to leave", desktop.settled)


TAP_SWITCH = "44x24+462+275"


@then("the tap to click switch is off")
def tap_is_off(desktop):
    # The switch is accent-coloured when on and surface-coloured when off, so the mean brightness
    # of its box tells the two apart. Read from the screen: the bug is that the screen lags the save.
    brightness = subprocess.run(
        [
            "magick",
            str(desktop.screenshot()),
            "-crop",
            TAP_SWITCH,
            "+repage",
            "-colorspace",
            "gray",
            "-format",
            "%[fx:mean]",
            "info:",
        ],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    on = float(brightness) > 0.5
    assert not on, (
        f"the tap switch still shows on after it was turned off ({brightness})"
    )
