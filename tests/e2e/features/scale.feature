Feature: Display scaling

  Scenario: a larger scale
    Given a running desktop
    When I set the scale to 150 percent
    Then the bar is half as tall again
    And clicking the larger clock opens the calendar
