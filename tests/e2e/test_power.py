from pathlib import Path

from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/power.feature")


@given("a desktop that never locks by itself")
def awake(desktop):
    assert not desktop.logged("idle, locking")


@when("I choose to lock after 3 seconds")
def choose(desktop):
    desktop.kit_session("input", "lock-after", "3")


@then("the screen locks without being asked")
def locked(desktop):
    wait("the screen to lock", lambda: desktop.logged("idle, locking"), 20)


@given("a desktop with settings open on the power page")
def page(desktop):
    desktop.press("KEY_LEFTALT", "KEY_S")
    wait("the settings window", lambda: desktop.logged("window at"), 30)
    wait("it to draw", desktop.settled)
    desktop.click(350, 454)
    wait(
        "the page to ask for the mode",
        lambda: desktop.asked("powerprofilesctl get") or desktop.asked("--get-state"),
        15,
    )
    wait("the page", desktop.settled)


@when("I click Power saver")
def saver(desktop):
    desktop.click(520, 404)


@then("the system is asked for power saver")
def asked(desktop):
    wait("the change", lambda: desktop.asked("powerprofilesctl set power-saver"), 10)


def cpufreq(desktop):
    Path(f"{desktop.fakes}.auto-cpufreq").touch()
    page(desktop)


@given("a desktop where auto-cpufreq is running, with the power page open")
def managed(desktop):
    cpufreq(desktop)


@given(
    "a desktop where auto-cpufreq is running and permission is refused, with the power page open"
)
def refused(desktop):
    Path(f"{desktop.fakes}.denied").touch()
    cpufreq(desktop)


@then("auto-cpufreq is told to save power, with permission")
def saving(desktop):
    wait("the change", lambda: desktop.asked("auto-cpufreq --force=powersave"), 10)
    assert desktop.asked("pkexec auto-cpufreq --force=powersave")


@then("power profiles are left alone")
def profiles_alone(desktop):
    assert not desktop.asked("powerprofilesctl")


@then("permission is asked for and auto-cpufreq is not changed")
def unchanged(desktop):
    wait("the request", lambda: desktop.asked("pkexec auto-cpufreq"), 10)
    assert not Path(f"{desktop.fakes}.cpufreq-mode").exists()
    assert not desktop.asked("auto-cpufreq --force=powersave\nauto-cpufreq")
