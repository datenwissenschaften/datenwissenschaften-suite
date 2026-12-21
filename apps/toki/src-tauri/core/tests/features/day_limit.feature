Feature: Day limit
  A day holds at most 24 hours across all of its entries.

  Background:
    Given a customer "Example Customer AG"
    And a project "Alpha" of "Example Customer AG"
    And a project "Beta" of "Example Customer AG"

  Scenario: A day of exactly 24 hours is accepted
    Given I entered "16" on "Alpha" for "Build" on 2026-03-02
    When I enter "8" on "Beta" for "Review" on 2026-03-02
    Then 2026-03-02 totals 96 quarter hours

  Scenario: Going over 24 hours is rejected and changes nothing
    Given I entered "16" on "Alpha" for "Build" on 2026-03-02
    And I entered "8" on "Beta" for "Review" on 2026-03-02
    When I enter "0:15" on "Beta" for "Docs" on 2026-03-02
    Then the entry is rejected with a message that mentions "24 h"
    And 2026-03-02 totals 96 quarter hours
    And 2026-03-02 has 2 entries

  Scenario: Replacing an entry only counts its new hours
    Given I entered "20" on "Alpha" for "Build" on 2026-03-02
    When I enter "24" on "Alpha" for "Build" on 2026-03-02
    Then 2026-03-02 totals 96 quarter hours

  Scenario: Moving an entry to another task only counts it once
    Given I entered "20" on "Alpha" for "Build" on 2026-03-02
    When I change the entry "Build" on 2026-03-02 to "Build and test" with "22"
    Then 2026-03-02 totals 88 quarter hours

  Scenario: Other days do not count
    Given I entered "24" on "Alpha" for "Build" on 2026-03-02
    When I enter "24" on "Alpha" for "Build" on 2026-03-03
    Then 2026-03-03 totals 96 quarter hours
