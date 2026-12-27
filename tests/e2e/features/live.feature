Feature: Settings apply in place

  Scenario: changing the look without restarting the shell
    Given a running desktop
    When I change the theme, the bar and the wallpaper
    Then the desktop shows each change
    And the shell was never restarted
