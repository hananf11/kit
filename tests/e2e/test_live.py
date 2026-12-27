import subprocess

from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/live.feature")

WALL = "#00C8C8"
BAR_GAP = "200x20+200+8"


def shell_starts(desktop):
    """Quickshell processes drawing this desktop's shell."""
    found = subprocess.run(
        ["pgrep", "-f", f"quickshell --no-color -p {desktop.dir}"],
        capture_output=True,
        check=False,  # nothing found is an answer
        text=True,
    )
    return found.stdout.split()


@given("a running desktop", target_fixture="before")
def running(desktop):
    return {"shell": shell_starts(desktop), "bar": desktop.pixels("#FAF6F0", BAR_GAP)}


@when("I change the theme, the bar and the wallpaper")
def change(desktop):
    picture = desktop.dir / "flat.png"
    subprocess.run(
        ["magick", "-size", "1280x800", f"xc:{WALL}", str(picture)], check=True
    )
    desktop.kit_trial("set", "wallpaper", "picture", str(picture))
    desktop.kit_trial("theme", "set", "daylight")
    desktop.kit_trial("set", "bar", "opacity", "100")


@then("the desktop shows each change")
def shown(desktop):
    wait(
        "the new wallpaper", lambda: desktop.pixels(WALL, "200x200+20+500") > 30000, 15
    )
    wait(
        "a solid bar in the new theme",
        lambda: desktop.pixels("#FAF6F0", BAR_GAP) > 3000,
        15,
    )


@then("the shell was never restarted")
def same(desktop, before):
    assert shell_starts(desktop) == before["shell"] != []
