Feature: Screen lock

  Scenario Outline: however it is locked, it stays secure
    Given a running desktop
    When I lock it by <way>
    Then the desktop is hidden
    And what I type shows in the password box
    And a wrong password does not unlock it
    And the right password brings the desktop back

    Examples:
      | way                   |
      | pressing the shortcut |
      | leaving it idle       |
      | running kit lock      |

  Scenario: a crashed lock screen never unlocks
    Given a running desktop
    When I lock it by running kit lock
    And the lock screen crashes
    Then a new lock screen appears without unlocking
    And the right password brings the desktop back

  Scenario: a lock screen that hangs is replaced
    Given a running desktop
    When I lock it by running kit lock
    And the first lock screen hangs
    Then a working lock screen replaces it within the deadline
    And the right password brings the desktop back
