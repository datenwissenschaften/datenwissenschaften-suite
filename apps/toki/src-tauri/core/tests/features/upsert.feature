Feature: Entries
  An entry is the hours of one task of one project on one day. Day, project and
  task are its key: entering hours again replaces the old value, and zero hours
  remove the entry.

  Background:
    Given a customer "Example Customer AG"
    And a project "PRJ-2026-01" of "Example Customer AG"

  Scenario: Entering hours creates an entry
    When I enter "1:30" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-02
    Then 2026-03-02 has 1 entry
    And 2026-03-02 holds 6 quarter hours of "PRJ-2026-01" for "ABC-1 Login page"

  Scenario: Entering hours again for the same key replaces them
    Given I entered "1:30" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-02
    When I enter "2" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-02
    Then 2026-03-02 has 1 entry
    And 2026-03-02 holds 8 quarter hours of "PRJ-2026-01" for "ABC-1 Login page"

  Scenario: The same task on another day is another entry
    Given I entered "1" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-02
    When I enter "2" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-03
    Then 2026-03-02 holds 4 quarter hours of "PRJ-2026-01" for "ABC-1 Login page"
    And 2026-03-03 holds 8 quarter hours of "PRJ-2026-01" for "ABC-1 Login page"

  Scenario: Spaces around the task do not make another key
    Given I entered "1" on "PRJ-2026-01" for "ABC-1" on 2026-03-02
    When I enter "2" on "PRJ-2026-01" for "  ABC-1 " on 2026-03-02
    Then 2026-03-02 has 1 entry
    And 2026-03-02 holds 8 quarter hours of "PRJ-2026-01" for "ABC-1"

  Scenario Outline: Zero hours remove the entry
    Given I entered "1:30" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-02
    When I enter "<zero>" on "PRJ-2026-01" for "ABC-1 Login page" on 2026-03-02
    Then 2026-03-02 has 0 entries

    Examples:
      | zero |
      | 0    |
      | 0:00 |
      |      |

  Scenario: Changing an entry's task moves its hours to the new key
    Given I entered "1:30" on "PRJ-2026-01" for "ABC-1 Login" on 2026-03-02
    When I change the entry "ABC-1 Login" on 2026-03-02 to "ABC-1 Login page" with "1:30"
    Then 2026-03-02 has 1 entry
    And 2026-03-02 holds 6 quarter hours of "PRJ-2026-01" for "ABC-1 Login page"

  Scenario: An entry needs a task
    When I enter "1" on "PRJ-2026-01" for " " on 2026-03-02
    Then the entry is rejected with a message that mentions "task"
    And 2026-03-02 has 0 entries

  Scenario: Hours that are not a duration change nothing
    Given I entered "1" on "PRJ-2026-01" for "ABC-1" on 2026-03-02
    When I enter "lots" on "PRJ-2026-01" for "ABC-1" on 2026-03-02
    Then the entry is rejected with a message that mentions "not a duration"
    And 2026-03-02 holds 4 quarter hours of "PRJ-2026-01" for "ABC-1"
