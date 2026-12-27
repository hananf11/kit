Feature: Ejecting drives

  Scenario: ejecting a stick with two partitions
    Given a desktop with a stick plugged in and the status menu open
    When I click eject
    Then both partitions are unmounted and the stick is powered off
    And the system disk is left alone

  Scenario: a drive that is still in use is not forced
    Given a desktop with a stick plugged in that is in use and the status menu open
    When I click eject
    Then the stick stays powered on
