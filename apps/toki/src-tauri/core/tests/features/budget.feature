Feature: Budget
  A project may have an hour budget. Its share used is the hours booked against
  the budget: Toki warns from 80 % and marks it over from 100 %.

  Scenario Outline: Budget states
    Given a budget of <budget> hours
    When <booked> hours are booked
    Then the budget is "<state>" at <percent> %

    Examples:
      | budget | booked | state   | percent |
      | 100    | 0      | ok      | 0       |
      | 100    | 79.75  | ok      | 79      |
      | 100    | 80     | warning | 80      |
      | 100    | 99.75  | warning | 99      |
      | 100    | 100    | over    | 100     |
      | 100    | 120.5  | over    | 120     |
      | 10     | 8      | warning | 80      |

  Scenario: All hours booked on the project count
    Given a customer "Example Customer AG"
    And a project "Alpha" of "Example Customer AG" with a budget of "10" hours
    And I entered "8" on "Alpha" for "Build" on 2026-02-27
    And I entered "1" on "Alpha" for "Test" on 2026-03-02
    Then the budget of "Alpha" is "warning" at 90 %

  Scenario: A project without a budget has no budget state
    Given a customer "Example Customer AG"
    And a project "Alpha" of "Example Customer AG"
    And I entered "8" on "Alpha" for "Build" on 2026-02-27
    Then "Alpha" has no budget
