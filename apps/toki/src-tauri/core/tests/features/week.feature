Feature: Week grid
  The week view is a grid for one ISO week: a row per project and task with
  hours that week, plus rows the user adds, and a cell per day. Editing a cell
  is the same as entering hours for that day.

  Background:
    Given a customer "Example Customer AG"
    And a project "Alpha" of "Example Customer AG"
    And a project "Beta" of "Example Customer AG"
    And I entered "2" on "Beta" for "Review" on 2026-03-02
    And I entered "1:30" on "Alpha" for "Build" on 2026-03-03
    And I entered "1" on "Alpha" for "Build" on 2026-03-08
    And I entered "4" on "Alpha" for "Build" on 2026-03-09
    And I entered "3" on "Alpha" for "Old task" on 2026-03-01

  Scenario: The week of any day runs from Monday to Sunday
    When I open the week of 2026-03-05
    Then the week is "2026-W10" from 2026-03-02 to 2026-03-08
    And the week before starts on 2026-02-23 and the week after on 2026-03-09

  Scenario: ISO weeks run across the end of a year
    When I open the week of 2027-01-01
    Then the week is "2026-W53" from 2026-12-28 to 2027-01-03

  Scenario: Rows are the project and task pairs with hours that week
    When I open the week of 2026-03-05
    Then the grid is:
      | project | task   | Mon  | Tue  | Wed  | Thu  | Fri  | Sat  | Sun  | total |
      | Alpha   | Build  | 0.00 | 1.50 | 0.00 | 0.00 | 0.00 | 0.00 | 1.00 | 2.50  |
      | Beta    | Review | 2.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 2.00  |
    And the day totals are "2.00, 1.50, 0.00, 0.00, 0.00, 0.00, 1.00" and the week totals "4.50"

  Scenario: Rows the user adds come after the others
    When I open the week of 2026-03-05 with an added row "Alpha" "Planning"
    Then the grid has 3 rows
    And the last row is "Alpha" "Planning" with 0.00 hours

  Scenario: An added row that already has hours is not doubled
    When I open the week of 2026-03-05 with an added row "Alpha" "Build"
    Then the grid has 2 rows

  Scenario: Editing a cell enters the hours of that day
    When I set the "Beta" "Review" cell on Wednesday of the week of 2026-03-05 to "0:45"
    Then 2026-03-04 holds 3 quarter hours of "Beta" for "Review"
    And 2026-03-02 holds 8 quarter hours of "Beta" for "Review"

  Scenario: Clearing a cell removes that day's entry
    When I set the "Beta" "Review" cell on Monday of the week of 2026-03-05 to ""
    Then 2026-03-02 has 0 entries
