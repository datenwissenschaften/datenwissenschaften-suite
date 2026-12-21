Feature: Task autocomplete
  While a task is typed, Toki suggests the project's earlier tasks, most recently
  used first. A task matches when the typed text starts the task or any of its
  words, ignoring case.

  Background:
    Given a customer "Example Customer AG"
    And a project "Alpha" of "Example Customer AG"
    And a project "Beta" of "Example Customer AG"
    And I entered "1" on "Alpha" for "ABC-1 Login page" on 2026-03-02
    And I entered "1" on "Alpha" for "ABC-2 Password reset" on 2026-03-05
    And I entered "1" on "Alpha" for "ABC-3 Login with SSO" on 2026-03-04
    And I entered "1" on "Beta" for "XYZ-9 Login audit" on 2026-03-06

  Scenario: Nothing typed yet suggests the project's tasks, most recent first
    When I type "" as a task of "Alpha"
    Then the suggestions are "ABC-2 Password reset, ABC-3 Login with SSO, ABC-1 Login page"

  Scenario: The typed text matches the start of the task
    When I type "abc-1" as a task of "Alpha"
    Then the suggestions are "ABC-1 Login page"

  Scenario: The typed text matches the start of any word
    When I type "LOGIN" as a task of "Alpha"
    Then the suggestions are "ABC-3 Login with SSO, ABC-1 Login page"

  Scenario: Text in the middle of a word does not match
    When I type "ogin" as a task of "Alpha"
    Then there are no suggestions

  Scenario: Another project's tasks are not suggested
    When I type "audit" as a task of "Alpha"
    Then there are no suggestions

  Scenario: A task used again moves to the top
    Given I entered "1" on "Alpha" for "ABC-1 Login page" on 2026-03-09
    When I type "" as a task of "Alpha"
    Then the suggestions are "ABC-1 Login page, ABC-2 Password reset, ABC-3 Login with SSO"
