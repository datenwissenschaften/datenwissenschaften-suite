Feature: Month dashboard
  The dashboard shows one month: hours and amount per customer and project, each
  project's budget state, and hours without a rate as unbilled.

  Background:
    Given a customer "Example Customer AG" with rates "90.00 from 2026-01-01; 100.00 from 2026-03-16"
    And a customer "Pro Bono e.V."
    And a project "Alpha" of "Example Customer AG" with a budget of "10" hours
    And a project "Beta" of "Example Customer AG" with rates "120.00 from 2026-01-01"
    And a project "Gamma" of "Pro Bono e.V."
    And I entered "2" on "Alpha" for "Build" on 2026-03-02
    And I entered "1:30" on "Alpha" for "Build" on 2026-03-16
    And I entered "0:15" on "Beta" for "Review" on 2026-03-03
    And I entered "3" on "Gamma" for "Help" on 2026-03-04
    And I entered "6" on "Alpha" for "Build" on 2026-02-27

  Scenario: Hours and amounts per project, each at the rate of its date
    When I open the dashboard for 2026-03
    Then the dashboard shows:
      | customer            | project | hours | amount | unbilled |
      | Example Customer AG | Alpha   | 3.50  | 330.00 | 0.00     |
      | Example Customer AG | Beta    | 0.25  | 30.00  | 0.00     |
      | Pro Bono e.V.       | Gamma   | 3.00  | 0.00   | 3.00     |

  Scenario: Totals per customer and for the month
    When I open the dashboard for 2026-03
    Then the customer "Example Customer AG" totals 3.75 hours, 360.00 euros and 0.00 unbilled hours
    And the customer "Pro Bono e.V." totals 3.00 hours, 0.00 euros and 3.00 unbilled hours
    And the month "March 2026" totals 6.75 hours, 360.00 euros and 3.00 unbilled hours

  Scenario: Budget states count all hours booked on the project
    When I open the dashboard for 2026-03
    Then the dashboard shows "Alpha" at 95 % of its budget, state "warning"
    And the dashboard shows no budget for "Beta"

  Scenario: Amounts are rounded to the cent once per project
    Given a customer "Odd Rates GmbH" with rates "33.33 from 2026-01-01"
    And a project "Delta" of "Odd Rates GmbH"
    And I entered "0:15" on "Delta" for "A" on 2026-03-02
    And I entered "0:15" on "Delta" for "B" on 2026-03-02
    When I open the dashboard for 2026-03
    Then the dashboard shows "Delta" earning 16.67 euros

  Scenario: Archived projects without hours that month are left out
    Given an archived project "Old" of "Example Customer AG"
    And a project "Idle" of "Example Customer AG"
    When I open the dashboard for 2026-03
    Then the dashboard lists "Idle" but not "Old"

  Scenario: A month that is not a month is rejected
    When I open the dashboard for 2026-13
    Then the dashboard is refused with a message that mentions "not a month"
