import time
from pathlib import Path

from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/drives.feature")

# The drives row, the first eject button under it, and the last once scrolled to the end.
DRIVES, EJECT, LAST = (1060, 207), (1232, 249), (1232, 417)


def open_menu(desktop):
    closed = desktop.screenshot()
    desktop.click(1250, 18)
    wait(
        "the menu",
        lambda: (
            desktop.difference(closed, desktop.screenshot(), "270x180+1000+46") > 4000
        ),
    )
    wait("the menu to fill", desktop.settled)
    desktop.click(*DRIVES)
    wait("the drives", desktop.settled)


@given("a desktop with a stick plugged in and the status menu open")
def plugged(desktop):
    Path(f"{desktop.fakes}.drives").touch()
    time.sleep(3)
    open_menu(desktop)


@given("a desktop with a stick plugged in that is in use and the status menu open")
def busy(desktop):
    Path(f"{desktop.fakes}.busy").touch()
    plugged(desktop)


@given("a desktop with a stick plugged in and the drives open")
def stick_open(desktop):
    plugged(desktop)


@given("a desktop with six drives plugged in and the drives open")
def many(desktop):
    Path(f"{desktop.fakes}.many").touch()
    plugged(desktop)


@when("I scroll to the last drive and eject it")
def last(desktop):
    desktop.move(1100, 330)
    desktop.scroll(30)
    time.sleep(1)
    desktop.screenshot(Path("/tmp/kitdeps/drives-many.png"))
    desktop.click(*LAST)


@then("the sixth drive is powered off")
def sixth(desktop):
    wait(
        "the last drive",
        lambda: desktop.asked("power-off --no-user-interaction -b /dev/sd6"),
        10,
    )


@then("Settings is still just below the drives")
def bounded(desktop):
    desktop.click(1060, 459)
    wait("the settings window", lambda: desktop.logged("window at"), 30)


@when("I open the power options while the drives are open")
def power(desktop):
    desktop.click(1060, 363)
    time.sleep(1)


@then("the drives close and Sleep can be chosen")
def sleep(desktop):
    desktop.click(1060, 351)
    wait("sleep", lambda: desktop.asked("systemctl suspend"), 10)


@when("I click eject")
def eject(desktop):
    desktop.screenshot(Path("/tmp/kitdeps/drives.png"))
    desktop.click(*EJECT)


@then("both partitions are unmounted and the stick is powered off")
def ejected(desktop):
    wait(
        "the stick to power off",
        lambda: desktop.asked("power-off --no-user-interaction -b /dev/sda"),
        10,
    )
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
