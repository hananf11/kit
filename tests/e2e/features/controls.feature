Feature: Controls in the status menu and settings

  Scenario Outline: the sliders change the real setting
    Given a desktop with the status menu open
    When I click along the <control> slider
    Then Kit asks the system to <change>

    Examples:
      | control    | change          |
      | brightness | set brightness  |
      | volume     | set the volume  |

  Scenario: the settings button opens settings
    Given a desktop with the status menu open
    When I click Settings
    Then the settings window opens

  Scenario: sleeping from the power options
    Given a desktop with the status menu open
    When I open the power options and choose Sleep
    Then Kit asks the system to sleep

  Scenario: joining a Wi-Fi network with a password
    Given a desktop with the status menu open
    When I click Settings
    And I open the network page and join "Cafe Kit" with a password
    Then the password reaches the network tool without appearing in its arguments
    And saved results were shown before searching

  Scenario: muting shows the volume as nothing
    Given a desktop with the status menu open
    When I click the speaker
    Then the volume slider is empty
    When I click the speaker
    Then the volume slider shows the level again

  Scenario: muting the microphone
    Given a desktop with the status menu open
    When I click the microphone
    Then Kit asks the system to mute the microphone
    And the microphone slider is empty
    And the speakers are left alone

  Scenario Outline: choosing between several audio devices
    Given a desktop with the status menu open
    When I click Settings
    And I open the sound page and choose the second <kind>
    Then Kit asks the system to use the <device>

    Examples:
      | kind       | device             |
      | output     | headset            |
      | microphone | headset microphone |

  Scenario: there is only ever one settings window
    Given a desktop with settings open
    When I open settings again
    Then the same window comes back

  Scenario Outline: the volume keys change the level and show it
    Given a desktop
    When I press the <key> key
    Then Kit asks the system to <change>
    And the level is shown over the screen and then goes away

    Examples:
      | key       | change              |
      | volume up | turn the volume up  |
      | mute      | mute the speakers   |
      | mic mute  | mute the microphone |

  Scenario: the joined network is not offered again
    Given a desktop with the status menu open
    And I am joined to "Cafe Kit" under a profile with another name
    When I click Settings
    And I open the network page and click where the first other network would be
    Then nothing tried to join a network

  Scenario Outline: changing the audio device from the quick menu
    Given a desktop with the status menu open
    When I choose the second <kind> from the menu
    Then Kit asks the system to use the <device>

    Examples:
      | kind       | device             |
      | output     | headset            |
      | microphone | headset microphone |
