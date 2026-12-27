Feature: Power settings

  Scenario: the screen locks after the chosen time
    Given a desktop that never locks by itself
    When I choose to lock after 3 seconds
    Then the screen locks without being asked

  Scenario: choosing a power mode on the power page
    Given a desktop with settings open on the power page
    When I click Power saver
    Then the system is asked for power saver

  Scenario: choosing a mode where auto-cpufreq manages power
    Given a desktop where auto-cpufreq is running, with the power page open
    When I click Power saver
    Then auto-cpufreq is told to save power, with permission
    And power profiles are left alone

  Scenario: a refused password changes nothing
    Given a desktop where auto-cpufreq is running and permission is refused, with the power page open
    When I click Power saver
    Then permission is asked for and auto-cpufreq is not changed
