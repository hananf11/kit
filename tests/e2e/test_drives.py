import time
from pathlib import Path

from desktop import wait
from pytest_bdd import given, parsers, scenarios, then, when

scenarios("features/drives.feature")

EJECT = (1232, 221)


def open_menu(desktop):
    closed = desktop.screenshot()
    desktop.click(1250, 18)
    wait("the menu", lambda: desktop.difference(closed, desktop.screenshot(), "270x180+1000+46") > 4000)
    wait("the menu to fill", desktop.settled)


@given("a desktop with a stick plugged in and the status menu open")
def plugged(desktop):
    Path(f"{desktop.fakes}.drives").touch()
    time.sleep(3)
    open_menu(desktop)


@given("a desktop with a stick plugged in that is in use and the status menu open")
def busy(desktop):
    Path(f"{desktop.fakes}.busy").touch()
    plugged(desktop)


@when("I click eject")
def eject(desktop):
    desktop.screenshot(Path("/tmp/kitdeps/drives.png"))
    desktop.click(*EJECT)


@then("both partitions are unmounted and the stick is powered off")
def ejected(desktop):
    wait("the stick to power off", lambda: desktop.asked("power-off --no-user-interaction -b /dev/sda"), 10)
    for part in ("sda1", "sda2"):
        assert desktop.asked(f"unmount --no-user-interaction -b /dev/{part}")


@then("the system disk is left alone")
def alone(desktop):
    assert not desktop.asked("nvme")


@then("the stick stays powered on")
def kept(desktop):
    wait("the attempt", lambda: desktop.asked("unmount"), 10)
    time.sleep(2)
    desktop.screenshot(Path("/tmp/kitdeps/drives-busy.png"))
    assert not desktop.asked("power-off")
