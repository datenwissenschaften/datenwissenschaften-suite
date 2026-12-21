Feature: Effective rate
  Each customer has a default hourly rate in euros, and a project may override
  it. Every rate is valid from a date, so old hours keep their old rate. Hours
  without any rate are unbilled.

  Background:
    Given a customer "Example Customer AG" with rates "90.00 from 2026-01-01; 100.00 from 2026-07-01"
    And a project "Alpha" of "Example Customer AG"
    And a project "Beta" of "Example Customer AG" with rates "120.00 from 2026-03-01"

  Scenario Outline: The rate valid on the entry's date applies
    Then the rate of "<project>" on <date> is "<rate>"

    Examples:
      | project | date       | rate     |
      | Alpha   | 2026-03-15 | 90.00    |
      | Alpha   | 2026-06-30 | 90.00    |
      | Alpha   | 2026-07-01 | 100.00   |
      | Alpha   | 2025-12-31 | unbilled |
      | Beta    | 2026-03-01 | 120.00   |
      | Beta    | 2026-02-28 | 90.00    |
      | Beta    | 2026-08-01 | 120.00   |

  Scenario: A customer without rates leaves hours unbilled
    Given a customer "Pro Bono e.V."
    And a project "Gamma" of "Pro Bono e.V."
    Then the rate of "Gamma" on 2026-03-15 is "unbilled"

  Scenario Outline: Rates are typed in euros
    When I save a customer "New GmbH" with rates "<typed> from 2026-01-01"
    Then the customer "New GmbH" has rates "<shown> from 2026-01-01"

    Examples:
      | typed    | shown  |
      | 95       | 95.00  |
      | 95,5     | 95.50  |
      | € 95.50  | 95.50  |
      | 0        | 0.00   |

  Scenario Outline: Rates that are not amounts in euros are rejected
    When I save a customer "New GmbH" with rates "<typed> from <date>"
    Then saving fails with a message that mentions "<message>"

    Examples:
      | typed  | date       | message                |
      | -5     | 2026-01-01 | not an amount in euros |
      | 95.555 | 2026-01-01 | not an amount in euros |
      | lots   | 2026-01-01 | not an amount in euros |
      | 95     | 2026-13-01 | not a date             |

  Scenario: Two rates may not start on the same day
    When I save a customer "New GmbH" with rates "90 from 2026-01-01; 95 from 2026-01-01"
    Then saving fails with a message that mentions "Two rates start on 2026-01-01"
