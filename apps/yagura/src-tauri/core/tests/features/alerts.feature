Feature: Alerts
  Equal alerts are one line per rule and agent. "Seen" hides a line until a newer alert arrives.

  Scenario: Twenty equal alerts are one line
    Given 20 alerts of rule "100" on "host-a", the newest 1 hour ago and one every minute before
    And 1 alert of rule "100" on "host-b", 2 hours ago
    Then the alerts are "100 host-a 20, 100 host-b 1"
    And the line "100 host-a" runs from 79 to 60 minutes ago

  Scenario: Seen hides the line, also after a restart, until a newer alert arrives
    Given 3 alerts of rule "100" on "host-a", the newest 2 hours ago and one every minute before
    When I mark "100" on "host-a" seen
    And Yagura restarts
    Then "100" on "host-a" has 0 new alerts
    And the attention log says "100" on "host-a" waited 2.03 hours
    When another alert of rule "100" on "host-a" arrives, 1 hour ago
    Then "100" on "host-a" has 1 new alert

  Scenario: An alert that arrived after the screen was drawn stays new
    Given 1 alert of rule "100" on "host-a", 2 hours ago
    When another alert of rule "100" on "host-a" arrives, 1 hour ago
    And I mark "100" on "host-a" seen on a screen that showed only the first
    Then "100" on "host-a" has 1 new alert

  Scenario: Marking an alert dated in the future never hides later ones
    Given 1 alert of rule "100" on "host-a", dated in 90 days
    When I mark "100" on "host-a" seen
    And another alert of rule "100" on "host-a" arrives, in 1 minute
    Then "100" on "host-a" has 2 new alerts
