Feature: Knowing when you are being recorded

  Scenario Outline: using the microphone or camera shows in the bar
    Given a desktop where nothing is recording
    When an app starts using the <device>
    Then the recording indicator appears
    And the status controls stay where they are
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

  Scenario: the indicator is drawn whole on a scaled screen
    Given a desktop where nothing is recording
    When an app starts using the microphone
    Then the recording indicator appears
    When the screen is scaled to 150 percent
    Then the indicator grows with it and is not cut off

  Scenario: the indicator keeps its distance from an app's icon
    Given a desktop where nothing is recording
    And an app with a tray icon
    When an app starts using the microphone
    Then the recording indicator appears
    And there is a full gap between it and the app's icon
