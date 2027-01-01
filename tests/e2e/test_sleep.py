import socket
from pathlib import Path

from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/sleep.feature")

# What logind sends, as `gdbus monitor` prints it.
ABOUT_TO_SLEEP = (
    "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (true,)"
)
WOKE = (
    "/org/freedesktop/login1: org.freedesktop.login1.Manager.PrepareForSleep (false,)"
)


def said(desktop, line):
    with Path(f"{desktop.fakes}.sleep").open("a") as out:
        out.write(line + "\n")


def held(desktop):
    return desktop.fakes.read_text().count("sleep inhibitor held")


@given("a running desktop")
def running(desktop):
    wait("sleep to be held", lambda: held(desktop) == 1, 20)


@when("the system says it is about to sleep")
def about_to_sleep(desktop):
    said(desktop, ABOUT_TO_SLEEP)


@then("the screen locks before the machine is let sleep")
def locks_first(desktop):
    wait("the lock", lambda: desktop.logged("session locked"), 30)
    wait("sleep to be let go", lambda: desktop.logged("letting the machine sleep"), 10)
    text = desktop.text()
    assert text.index("session locked") < text.index("letting the machine sleep")
    assert "sleep inhibitor released" in desktop.fakes.read_text()
    assert not desktop.logged("letting it sleep anyway")


@when("the system says it has woken")
def woke(desktop):
    said(desktop, WOKE)


@then("the desktop is still locked and ready for the next sleep")
def still_locked(desktop):
    wait("sleep to be held again", lambda: held(desktop) == 2, 10)
    assert not desktop.logged("session unlocked")


@when("the lid is closed")
def lid(desktop):
    # The compositor's own socket takes the same path a real lid switch does.
    with socket.socket(socket.AF_UNIX) as sock:
        sock.connect(str(desktop.run_dir / f"kit-{desktop.inner}.sock"))
        sock.sendall(b"lid\n")


@then("the screen locks")
def locks(desktop):
    wait("the lock", lambda: desktop.logged("session locked"), 30)
    assert desktop.logged("lid closed, locking")


@then("the machine is let sleep even though the lock screen is slow")
def not_held_forever(desktop):
    wait(
        "the machine to be let sleep",
        lambda: desktop.logged("letting it sleep anyway"),
        15,
    )
    assert "sleep inhibitor released" in desktop.fakes.read_text()
