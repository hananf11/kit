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

  Scenario: each screen can be identified
    Given a desktop with one screen
    When a second monitor is plugged in
    And I open a terminal on the first screen
    And I ask which screen is which
    Then both screens show their number over everything, and see-through
    And the numbers go away by themselves

  Scenario: the bar can stay on the main screen only
    Given a desktop with one screen
    When a second monitor is plugged in
    And I make the second screen the main one
    And I ask for the bar on the main screen only
    Then only the second screen has a bar
    And the volume level shows on the second screen

  Scenario: screens can be rearranged
    Given a desktop with one screen
    When a second monitor is plugged in
    And I open a terminal on the second screen
    And I move the second screen to the left of the first
    Then the second screen's window is on the left

  Scenario: dragging a screen in settings rearranges them
    Given a desktop with one screen
    When a second monitor is plugged in
    And I drag the second screen to the left in settings
    Then the second screen is on the left

  Scenario: a screen with fewer pixels is drawn smaller
    Given a desktop with one screen
    When a smaller monitor is plugged in
    And I open the display settings
    Then its box is about half the size of the first

  Scenario: each screen has its own scale
    Given a desktop with one screen
    When a second monitor is plugged in
    And I make the second screen twice as large
    Then only the second screen's bar is taller
    And the second screen keeps its scale when plugged in again

  Scenario: nothing overlaps on a narrow screen
    Given a desktop with one screen
    When a smaller monitor is plugged in
    Then the workspaces keep clear of the clock
