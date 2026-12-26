Feature: Working on the desktop

  # Known failure, to fix later.
  @xfail
  Scenario: windows stay on their own workspace
    Given a desktop with a terminal open
    When I press Alt and 2
    Then the terminal is out of sight
    When I press Alt and 1
    Then the terminal is back

  Scenario: locking from the action menu
    Given a running desktop
    When I open the action menu and choose "lock"
    Then the screen locks

  # Known failure, to fix later.
  @xfail
  Scenario: a notification appears
    Given a running desktop
    When an app sends a notification
    Then it shows at the top right
