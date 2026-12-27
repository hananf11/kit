Feature: Knowing when you are being recorded

  Scenario Outline: using the microphone or camera shows in the bar
    Given a desktop where nothing is recording
    When an app starts using the <device>
    Then the recording indicator appears
    When the app stops
    Then the indicator goes after a few seconds

    Examples:
      | device     |
      | microphone |
      | camera     |

  Scenario: the lock screen does not hide it
    Given a desktop where nothing is recording
    When an app starts using the microphone
    And I lock the screen while it records
    Then the recording indicator appears
