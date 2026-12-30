Feature: The board and its rules

  Background:
    Given today is 2027-01-04

  Scenario: A new todo becomes a readable file
    When I add "Steuerbescheid prüfen" to ready
    Then the file "2027-01-04-steuerbescheid-pruefen.md" says "title: Steuerbescheid prüfen"
    And the log's last line is "me: added to ready"

  Scenario: Two todos with the same title
    When I add "Call back" to ready
    And I add "Call back" to ready
    Then ready holds 2 todos

  Scenario: A fourth todo for today
    Given today holds 3 todos of mine
    And "Fourth" is in ready
    When I move "Fourth" to today
    Then it is refused because today is full
    And "Fourth" is in ready

  Scenario: Claude's own work takes no place in today
    Given today holds 3 todos of mine
    And "Check the logs" for claude is in ready
    When I move "Check the logs" to today
    Then "Check the logs" is in today

  Scenario: Starting a todo of a full day
    Given today holds 3 todos of mine
    When I move "Mine 1" to doing
    Then "Mine 1" is in doing

  Scenario: What is in progress still takes its place in today
    Given today holds 3 todos of mine
    And "Fourth" is in ready
    When I move "Mine 1" to doing
    And I move "Fourth" to today
    Then it is refused because today is full

  Scenario: A full day can still be edited
    Given today holds 3 todos of mine
    When I rename "Mine 1" to "Mine, better"
    Then "Mine, better" is in today

  Scenario: Waiting needs a reason
    Given "Contract" is in ready
    When I move "Contract" to waiting
    Then it is refused because waiting needs a reason

  Scenario Outline: A todo comes back on its day
    Given "Delete the copy" waits until <day>
    When the board is read
    Then "Delete the copy" is in <column>

    Examples:
      | day        | column  |
      | 2027-01-05 | waiting |
      | 2027-01-04 | ready   |
      | 2026-12-30 | ready   |

  Scenario: Done todos leave the board after a week and stay in the folder
    Given "Old" was done on 2026-12-28
    And "Recent" was done on 2026-12-29
    When the board is read
    Then the board shows "Recent" and not "Old"
    And the folder still has both files

  Scenario: A proposal is turned down
    Given "Buy a printer" is in inbox
    When I reject "Buy a printer"
    Then "Buy a printer" is in done
    And its file says "rejected: yes"
    And its file says "done: 2027-01-04"

  Scenario: Taking a rejected proposal back
    Given "Buy a printer" is in inbox
    When I reject "Buy a printer"
    And I move "Buy a printer" to ready
    Then its file does not say "rejected"
