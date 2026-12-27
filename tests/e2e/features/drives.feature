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

  Scenario: many drives do not take over the menu
    Given a desktop with six drives plugged in and the drives open
    When I scroll to the last drive and eject it
    Then the sixth drive is powered off
    And Settings is still just below the drives

  Scenario: only one section of the menu is open
    Given a desktop with a stick plugged in and the drives open
    When I open the power options while the drives are open
    Then the drives close and Sleep can be chosen
