Feature: Icons that running apps put in the bar

  Scenario: an app's icon appears, answers a click and goes away with the app
    Given a running desktop
    When an app with a tray icon starts
    Then its icon is at the right of the bar
    When I click its icon
    Then the app is told
    When the app quits
    Then its icon is gone
