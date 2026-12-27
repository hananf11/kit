import subprocess
import time
from pathlib import Path

from desktop import wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/controls.feature")

# Rows of the status menu on the 1280x800 test screen.
SLIDERS = {"brightness": 56, "volume": 92}
SETTINGS, POWER, SLEEP = 271, 343, 379
CHANGES = {
    "set brightness": "brightnessctl -q -c backlight set",
    "set the volume": "pactl set-sink-volume",
    "sleep": "systemctl suspend",
}


@given("a desktop with the status menu open")
def menu_open(desktop):
    closed = desktop.screenshot()
    desktop.click(1250, 18)
    wait(
        "the menu",
        lambda: (
            desktop.difference(closed, desktop.screenshot(), "270x180+1000+46") > 4000
        ),
    )
    wait("the menu to fill", desktop.settled)


@when(parsers.parse("I click along the {control} slider"))
def slide(desktop, control):
    desktop.click(1140, SLIDERS[control])


@then(parsers.parse("Kit asks the system to {change}"))
def asked(desktop, change):
    wait(change, lambda: desktop.asked(CHANGES[change]), 10)


@when("I click Settings")
def settings(desktop):
    desktop.click(1060, SETTINGS)


@then("the settings window opens")
def opened(desktop):
    wait("the settings window", lambda: desktop.logged("window at"), 30)


@when("I open the power options and choose Sleep")
def sleep(desktop):
    desktop.click(1060, POWER)
    time.sleep(1)
    desktop.click(1060, SLEEP)


@when(parsers.parse('I open the network page and join "{name}" with a password'))
def join(desktop, name):
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    time.sleep(3)
    desktop.click(350, 340)
    wait("the list of networks", lambda: desktop.asked("device wifi list"), 15)
    time.sleep(2)
    desktop.click(522, 408)
    time.sleep(1)
    desktop.type("secret")
    desktop.press("KEY_ENTER")


@then("the password reaches the network tool without appearing in its arguments")
def joined(desktop):
    wait("the password", lambda: desktop.asked("password on stdin: secret"), 15)
    assert not desktop.asked("connect Cafe Kit secret")


# The volume slider's track, and the colour of its filled part.
TRACK, FILL = "170x8+1038+88", "#F6B76B"


@when("I click the speaker")
def speaker(desktop):
    desktop.click(1016, SLIDERS["volume"])


@then("the volume slider is empty")
def empty(desktop):
    wait("an empty slider", lambda: desktop.pixels(FILL, TRACK) == 0, 10)


@then("the volume slider shows the level again")
def level(desktop):
    wait("the level", lambda: desktop.pixels(FILL, TRACK) > 200, 10)


MICROPHONE, MIC_TRACK = 135, "170x8+1038+132"
CHANGES |= {
    "mute the microphone": "pactl set-source-mute @DEFAULT_SOURCE@ toggle",
    "use the headset": "pactl set-default-sink headset",
    "use the headset microphone": "pactl set-default-source headset-mic",
}
# Each dropdown on the sound page, and its second choice once open.
DROPDOWN = {"output": ((700, 355), (700, 436)), "microphone": ((700, 478), (700, 558))}


@when("I click the microphone")
def microphone(desktop):
    desktop.click(1016, MICROPHONE)


@then("the microphone slider is empty")
def mic_empty(desktop):
    wait("an empty slider", lambda: desktop.pixels(FILL, MIC_TRACK) == 0, 10)


@then("the speakers are left alone")
def speakers_alone(desktop):
    assert not desktop.asked("set-sink-mute")


@when(parsers.parse("I open the sound page and choose the second {kind}"))
def second(desktop, kind):
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    time.sleep(3)
    desktop.click(350, 302)
    wait("the devices", lambda: desktop.asked("list sources"), 15)
    wait("the page to settle", desktop.settled)
    closed, second = DROPDOWN[kind]
    desktop.click(*closed)
    time.sleep(1)
    desktop.click(*second)


@given("a desktop with settings open", target_fixture="empty")
def already(desktop):
    empty = desktop.screenshot()
    desktop.press("KEY_LEFTALT", "KEY_S")
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    time.sleep(2)
    return empty


@when("I open settings again")
def again(desktop):
    desktop.press("KEY_LEFTALT", "KEY_S")


@then("the same window comes back")
def one(desktop, empty):
    wait(
        "the window to come forward",
        lambda: desktop.logged("kit-compositor: presented"),
        15,
    )
    time.sleep(3)
    # Closing one window leaves none.
    desktop.press("KEY_LEFTALT", "KEY_Q")
    wait(
        "an empty desktop",
        lambda: (
            desktop.difference(empty, desktop.screenshot(), "600x400+340+200") < 3000
        ),
        15,
    )


@then("saved results were shown before searching")
def saved_first(desktop):
    calls = desktop.fakes.read_text()
    assert -1 < calls.find("--rescan no") < calls.find("--rescan auto")


CHANGES |= {
    "turn the volume up": "pactl set-sink-volume @DEFAULT_SINK@ +5%",
    "mute the speakers": "pactl set-sink-mute @DEFAULT_SINK@ toggle",
}
KEYS = {"volume up": "KEY_VOLUMEUP", "mute": "KEY_MUTE", "mic mute": "KEY_MICMUTE"}
OVERLAY = "260x48+510+656"


@given("a desktop", target_fixture="before")
def plain(desktop):
    wait("the desktop to settle", desktop.settled)
    return desktop.screenshot()


@when(parsers.parse("I press the {key} key"))
def press(desktop, key):
    desktop.press(KEYS[key])


@then("the level is shown over the screen and then goes away")
def overlay(desktop, before):
    wait(
        "the overlay",
        lambda: desktop.difference(before, desktop.screenshot(), OVERLAY) > 400,
        10,
    )
    wait(
        "the overlay to go",
        lambda: desktop.difference(before, desktop.screenshot(), OVERLAY) < 300,
        10,
    )


@given(parsers.parse('I am joined to "{name}" under a profile with another name'))
def joined_under_profile(desktop, name):
    Path(f"{desktop.fakes}.joined").touch()
    time.sleep(3)


@when("I open the network page and click where the first other network would be")
def click_other(desktop):
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    time.sleep(3)
    desktop.click(350, 340)
    wait("the list of networks", lambda: desktop.asked("device wifi list"), 15)
    time.sleep(2)
    desktop.click(522, 408)
    time.sleep(1)
    desktop.type("secret")
    desktop.press("KEY_ENTER")
    time.sleep(1)


@then("nothing tried to join a network")
def not_joined(desktop):
    assert not desktop.asked("device wifi connect")


@when(parsers.parse("I choose the second {kind} from the menu"))
def from_menu(desktop, kind):
    slider = {"output": SLIDERS["volume"], "microphone": MICROPHONE}[kind]
    desktop.click(1248, slider)
    wait("the devices", desktop.settled)
    # The first device is just under the slider, the second under that.
    desktop.click(1100, slider + 72)


# Where the menu's network page puts things on the 1280x800 test screen.
NETWORKS_ROW, CURRENT, DISCONNECT, FORGET, WIFI_SWITCH = (
    (1060, 171),
    (1060, 133),
    (1060, 169),
    (1060, 205),
    (1238, 91),
)


@when("I turn the menu to the networks page")
def networks_page(desktop):
    time.sleep(3)
    desktop.click(*NETWORKS_ROW)
    wait("the page", desktop.settled)


@when("I open the joined network")
def open_current(desktop):
    desktop.click(*CURRENT)
    wait("its actions", desktop.settled)


@when("I click Disconnect")
def click_disconnect(desktop):
    desktop.click(*DISCONNECT)


@when("I click Forget")
def click_forget(desktop):
    desktop.click(*FORGET)
    time.sleep(1)


@when("I click the Wi-Fi switch")
def click_switch(desktop):
    desktop.click(*WIFI_SWITCH)


@then("Kit asks the network tool to disconnect from the Wi-Fi device")
def asked_disconnect(desktop):
    wait("the disconnect", lambda: desktop.asked("device disconnect wlan0"), 10)


@then("nothing was forgotten yet")
def not_forgotten(desktop):
    assert not desktop.asked("connection delete")


@then("Kit asks the network tool to forget the saved network")
def asked_forget(desktop):
    wait("the delete", lambda: desktop.asked("connection delete id Cafe Kit 1"), 10)


@then("Kit asks the network tool to turn Wi-Fi off")
def asked_off(desktop):
    wait("the radio", lambda: desktop.asked("radio wifi off"), 10)


# The "Not connected" row of the networks page on the 1280x800 test screen: where a symbol would sit.
WIFI_SYMBOL = "22x22+1003+126"


@then("the Wi-Fi row says not connected without a Wi-Fi symbol")
def no_wifi_symbol(desktop):
    # Brightest pixel in the symbol's box, 0 (black) to 1 (white). The menu's background is dark
    # and a drawn symbol is near white, so anything bright there is the symbol.
    brightest = subprocess.run(
        [
            "magick",
            str(desktop.screenshot()),
            "-crop",
            WIFI_SYMBOL,
            "+repage",
            "-colorspace",
            "gray",
            "-format",
            "%[fx:maxima]",
            "info:",
        ],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    assert float(brightest) < 0.4, (
        f"a Wi-Fi symbol is drawn on Not connected ({brightest})"
    )


# The Bluetooth row sits on the main status menu, under Not connected, with its own switch.
BLUETOOTH_SWITCH = (1226, 207)


@when("I click the Bluetooth switch")
def click_bluetooth(desktop):
    desktop.click(*BLUETOOTH_SWITCH)


@then("Kit asks the Bluetooth tool to turn the adapter off")
def asked_bluetooth_off(desktop):
    wait("the adapter", lambda: desktop.asked("bluetoothctl power off"), 10)


# The first paired device's row, under the Bluetooth switch on the main menu (screen pixels).
HEADPHONES_ROW = (1100, 235)


@when("I click the Headphones row")
def click_headphones(desktop):
    desktop.click(*HEADPHONES_ROW)


@then("Kit asks the Bluetooth tool to connect to Headphones")
def asked_connect(desktop):
    wait(
        "the connect",
        lambda: desktop.asked("bluetoothctl connect 41:42:43:44:45:46"),
        10,
    )


@given("Headphones is connected")
def headphones_connected(desktop):
    # The fake reports a device as connected while this marker file exists.
    desktop.fakes.parent.joinpath(desktop.fakes.name + ".bt-connected").touch()


@when("I click the Headphones row once the menu has checked")
def click_connected_headphones(desktop):
    # The menu checks which devices are connected every few seconds; let one check run first.
    time.sleep(4)
    desktop.click(*HEADPHONES_ROW)


@then("Kit asks the Bluetooth tool to disconnect Headphones")
def asked_headphones_off(desktop):
    wait(
        "the disconnect",
        lambda: desktop.asked("bluetoothctl disconnect 41:42:43:44:45:46"),
        10,
    )
