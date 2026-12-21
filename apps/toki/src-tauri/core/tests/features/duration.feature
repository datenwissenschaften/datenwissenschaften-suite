Feature: Duration parsing
  Hours are typed the way people say them and stored as whole quarter hours.
  Anything that is not a positive multiple of a quarter hour, up to 24 h, is
  rejected with a message.

  Scenario Outline: Accepted ways to write hours
    When I type the duration "<typed>"
    Then it is <quarters> quarter hours
    And it reads as "<hours>" hours

    Examples:
      | typed | quarters | hours |
      | 1:30  | 6        | 1.50  |
      | 0:15  | 1        | 0.25  |
      | 1.5   | 6        | 1.50  |
      | 1,5   | 6        | 1.50  |
      | 1.25  | 5        | 1.25  |
      | 90m   | 6        | 1.50  |
      | 2     | 8        | 2.00  |
      | 24    | 96       | 24.00 |
      |  3:45 | 15       | 3.75  |

  Scenario Outline: Rejected durations
    When I type the duration "<typed>"
    Then the duration is rejected with a message that mentions "<message>"

    Examples:
      | typed | message            |
      | abc   | is not a duration  |
      |       | is not a duration  |
      | 1:3   | is not a duration  |
      | 1:60  | is not a duration  |
      | -1    | is not a duration  |
      | 0     | more than zero     |
      | 0:00  | more than zero     |
      | 1.1   | quarter hour       |
      | 10m   | quarter hour       |
      | 1.333 | quarter hour       |
      | 24.25 | more than 24 hours |
      | 25:00 | more than 24 hours |

  Scenario: Budgets may be larger than a day
    When I type the budget "120"
    Then it is 480 quarter hours

  Scenario: Budgets are quarter hours too
    When I type the budget "10.1"
    Then the duration is rejected with a message that mentions "quarter hour"
