Feature: Keeping app icons on the bar or in the menu

  # Not built yet: each is marked as a known failure until it is.
  Background:
    Given a desktop with an app that has a tray icon

  @xfail
  Scenario: a new app's icon waits in the menu, not on the bar
    Then its icon is not on the bar
    When I open the status menu
    Then its icon is in the apps section, apart from the quick controls

  @xfail
  Scenario: pinning puts it on the bar
    When I open the status menu
    And I pin the app
    Then its icon is on the bar
    When I click its icon on the bar
    Then the app is told

  @xfail
  Scenario: unpinning takes it off the bar again
    Given the app is pinned
    When I open the status menu
    And I unpin the app
    Then its icon is not on the bar
    And its icon is still in the apps section

  @xfail
  Scenario: a pin is remembered when the app restarts
    Given the app is pinned
    When the app quits and starts again
    Then its icon is on the bar

  @xfail
  Scenario: an app that is not pinned can still be used from the menu
    When I open the status menu
    And I click its icon in the apps section
    Then the app is told

  @xfail
  Scenario: many apps do not take over the menu
    Given six apps with tray icons
    When I open the status menu
    Then the apps section scrolls
    And Settings is still on the screen
