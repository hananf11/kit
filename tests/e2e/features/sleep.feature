Feature: Locking when the machine sleeps

  Scenario: the screen is locked before the machine sleeps
    Given a running desktop
    When the system says it is about to sleep
    Then the screen locks before the machine is let sleep
    When the system says it has woken
    Then the desktop is still locked and ready for the next sleep

  Scenario: closing the lid locks the screen
    Given a running desktop
    When the lid is closed
    Then the screen locks

  Scenario: a lock screen that hangs does not keep the machine awake
    Given a running desktop
    When the system says it is about to sleep
    Then the machine is let sleep even though the lock screen is slow
