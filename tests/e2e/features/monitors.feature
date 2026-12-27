Feature: More than one monitor

  # Not built yet: Kit drives a single screen. These say what it has to do.
  @xfail
  Scenario: a second monitor gets a desktop of its own
    Given a desktop with one screen
    When a second monitor is plugged in
    Then both screens have a bar and a wallpaper

  @xfail
  Scenario: locking covers every screen
    Given a desktop with one screen
    When a second monitor is plugged in
    And I lock the screen
    Then neither screen shows the desktop

  @xfail
  Scenario: unplugging a monitor keeps its windows
    Given a desktop with one screen
    When a second monitor is plugged in
    And I open a terminal on the second screen
    And the second monitor is unplugged
    Then the terminal is on the first screen
