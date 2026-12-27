from desktop import wait
from pytest_bdd import given, scenarios, then, when

scenarios("features/scale.feature")

# Below the bar at 100%, inside it at 150%.
GROWN = "300x10+500+40"


@given("a running desktop", target_fixture="before")
def running(desktop):
    return desktop.screenshot()


@when("I set the scale to 150 percent")
def set_scale(desktop):
    desktop.kit("scale", "1.5")


@then("the bar is half as tall again")
def taller(desktop, before):
    wait(
        "the taller bar",
        lambda: desktop.difference(before, desktop.screenshot(), GROWN) > 300,
        20,
    )


@then("clicking the larger clock opens the calendar")
def calendar(desktop):
    wait("the screen to settle", desktop.settled)
    closed = desktop.screenshot()
    desktop.click(120, 27)
    wait(
        "the calendar",
        lambda: (
            desktop.difference(closed, desktop.screenshot(), "400x400+10+70") > 40000
        ),
        15,
    )
