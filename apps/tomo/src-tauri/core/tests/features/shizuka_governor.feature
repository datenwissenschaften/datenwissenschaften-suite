Feature: The governor switches tiers without flapping
  A higher tier must be wanted for 6 s before switching up, a lower one for 75 s
  before stepping down by one tier. On battery Auto never goes above Balanced.

  Scenario: It waits before switching up and before stepping down
    Given the governor is at "quiet"
    When the score is 1.5 at 0 s
    Then the governor keeps "quiet"
    When the score is 1.5 at 6.1 s
    Then the governor switches to "balanced"
    When the score is 0.2 at 20 s
    Then the governor keeps "balanced"
    When the score is 0.2 at 95.1 s
    Then the governor switches to "quiet"

  Scenario: It steps down one tier at a time
    Given the governor is at "performance"
    When the score is 0.1 at 0 s
    And the score is 0.1 at 75.1 s
    Then the governor switches to "balanced"

  Scenario: On battery it stops at Balanced
    Given the governor is at "quiet"
    When the score is 2.8 at 0 s on battery
    And the score is 2.8 at 10 s on battery
    Then the governor switches to "balanced"

  Scenario: A forced tier applies at once
    Given the governor is at "quiet"
    When "performance" is forced at 3 s
    Then the governor switches to "performance"
