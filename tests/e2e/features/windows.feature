Feature: Where windows go

  Background:
    Given a desktop with a window

  Scenario: a new window opens in the middle
    Then the window is at 288,170 sized 704x496

  Scenario Outline: snapping by dragging to an edge
    When I drag the window to the <edge>
    Then the window is at <place>

    Examples:
      | edge         | place                |
      | left edge    | 0,36 sized 640x764   |
      | right edge   | 640,36 sized 640x764 |
      | top edge     | 0,36 sized 1280x764  |

  Scenario: the preview shows before letting go
    When I hold the window against the left edge
    Then the left half is highlighted
    When I let go
    Then the window is at 0,36 sized 640x764

  Scenario: dragging a snapped window away gives back its size
    When I drag the window to the left edge
    And I drag the window to the middle
    Then the window is 704x496 again

  Scenario: maximise and restore
    When I click the maximise button
    Then the window is at 0,36 sized 1280x764
    When I click the maximise button
    Then the window is at 288,170 sized 704x496

  Scenario: a window keeps its place on another workspace
    When I drag the window to the right edge
    And I move the window to workspace 3 and follow it
    Then the window is at 640,36 sized 640x764
    And the screen shows the window

  Scenario: a window opened under a still pointer can be scrolled
    Then the app under the pointer has it

  # The title bar, with its buttons, must stay reachable, or a window can be lost.
  Scenario Outline: a window cannot be dragged off the screen
    When I drag the window far past the <edge>
    Then its whole title bar is still on the screen

    Examples:
      | edge           |
      | bottom         |
      | bottom left    |
      | bottom right   |
