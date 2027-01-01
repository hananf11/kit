import re

import pytest
from desktop import IDLE_SECONDS, REPO, Desktop


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item, call):
    report = yield
    desktop = getattr(item, "desktop", None)
    if report.when == "call" and report.failed and desktop:
        name = re.sub(r"[^A-Za-z0-9]+", "-", item.name).strip("-")
        desktop.keep(REPO / "target/test" / name)
        report.sections.append(("Kit", f"screenshot and logs in target/test/{name}"))
    return report


@pytest.fixture
def desktop(request):
    # Only the idle scenario may lock by itself; anywhere else it would be interference.
    desktop = Desktop(IDLE_SECONDS if "idle" in request.node.name else 0)
    # A scenario that samples the middle of an animation asks for it to be slowed.
    if "glides" in request.node.name:
        desktop.motion_slow = "12"
    if "hangs" in request.node.name:
        # A lock screen that starts and never locks. It is replaced after the deadline.
        desktop.extra_env = {
            "KIT_LOCK_DEADLINE_SECS": "4",
            "KIT_LOCK_WRAP": str(REPO / "tests/e2e/fakes/hang-once"),
        }
    if "slow" in request.node.name:
        # A lock screen that starts and never locks, so the machine must be let sleep regardless.
        desktop.extra_env = {
            "KIT_LOCK_WRAP": str(REPO / "tests/e2e/fakes/hang-forever")
        }
    request.node.desktop = desktop
    try:
        try:
            desktop.start()
        except Exception:
            desktop.keep(REPO / "target/test/setup")
            raise
        yield desktop
    finally:
        desktop.stop()
