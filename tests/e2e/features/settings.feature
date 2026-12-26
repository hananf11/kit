Feature: Settings

  Scenario: picking a wallpaper from thumbnails
    Given a desktop with a dozen pictures of my own
    When I open settings by pressing the shortcut
    And I open the wallpaper pictures
    And I scroll to the last of my pictures and click it
    Then it becomes my wallpaper
