Feature: Working on the desktop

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
    Then it shows at the bottom right

  Scenario Outline: windows cannot be moved under the top bar
    Given a desktop with a window open at <scale> percent
    When I drag the window to the top of the screen
    Then it stops below the bar

    Examples:
      | scale |
      | 100   |
      | 150   |

  Scenario: windows animate unless animations are turned off
    Given a desktop with a window open at 100 percent
    Then the window eased in
    When I turn animations off
    And I snap the window left
    Then nothing was animated

  Scenario: dropping a dragged window does not animate it
    Given a desktop with a window open at 100 percent
    When I drag the window a little to the right
    Then nothing was animated

  Scenario: the workspace indicator glides between numbers instead of jumping
    Given a desktop with the animations slowed down
    When I switch to workspace 2
    Then the indicator passes between workspace 1 and workspace 2
