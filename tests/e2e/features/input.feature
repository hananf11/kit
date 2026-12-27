Feature: Keyboard and touchpad settings

  Scenario: a new layout changes what the keys type
    Given a desktop with a terminal to close
    When I choose the French keyboard layout
    And I press Alt and the key that is Q in French
    Then the terminal closes

  Scenario: a layout that does not exist is refused
    Given a desktop with a terminal to close
    When I ask for a layout that does not exist
    Then Kit says no and keeps the old one

  Scenario: settings are remembered
    Given a desktop with a terminal to close
    When I turn tapping off and slow the key repeat
    Then Kit has saved both

  Scenario: the keyboard page changes the layout
    Given a desktop with settings open on the keyboard page
    When I click the French layout
    Then the compositor uses the French layout

  Scenario: the touchpad switch shows the state it saved
    Given a desktop with settings open on the touchpad page
    When I click the tap to click switch
    Then the tap to click switch is off
