Feature: Deleting customers and projects
  Typos and test data can be deleted. Anything with booked hours can't: those
  hours are behind reports already sent. A finished project is archived instead.

  Background:
    Given a customer "Example Customer AG" with rates "90.00 from 2026-01-01"
    And a project "Alpha" of "Example Customer AG" with rates "120.00 from 2026-03-01"

  Scenario: A project without hours can be deleted, with its rates
    When I delete the project "Alpha"
    Then there is no project "Alpha"

  Scenario: A project with hours can't be deleted
    Given I entered "2" on "Alpha" for "Setup" on 2026-03-02
    When I delete the project "Alpha"
    Then deleting fails with a message that mentions "archive it instead"
    And there is a project "Alpha"

  Scenario: A customer without projects can be deleted, with its rates
    Given a customer "Typo GmbH" with rates "80.00 from 2026-01-01"
    When I delete the customer "Typo GmbH"
    Then there is no customer "Typo GmbH"

  Scenario: A customer with projects can't be deleted
    When I delete the customer "Example Customer AG"
    Then deleting fails with a message that mentions "delete its projects first"
    And there is a customer "Example Customer AG"
