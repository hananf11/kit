Feature: More than one monitor

  # The second monitor is a pretend one: the test window is cut in two, side by side.
  Scenario: a second monitor gets a desktop of its own
    Given a desktop with one screen
    When a second monitor is plugged in
    Then both screens have a bar and a wallpaper

  Scenario: a window can be dragged to the second screen
    Given a desktop with one screen
    When a second monitor is plugged in
    And I open a terminal on the first screen
    And I drag the terminal to the second screen
    Then the terminal is on the second screen

  Scenario: locking covers every screen
    Given a desktop with one screen
    When a second monitor is plugged in
    And I lock the screen
    Then neither screen shows the desktop

  Scenario: unplugging a monitor keeps its windows
    Given a desktop with one screen
    When a second monitor is plugged in
    And I open a terminal on the second screen
    And the second monitor is unplugged
    Then the terminal is on the first screen
