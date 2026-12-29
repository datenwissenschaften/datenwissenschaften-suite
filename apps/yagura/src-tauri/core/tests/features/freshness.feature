Feature: Age of the evidence
  Missing, late or misdated evidence is a warning, never "all fine". Late is twice the category's interval.

  Background:
    Given every category has fresh evidence with nothing to worry about

  Scenario Outline: A status is judged by when it was received
    When "dns" (every 1 hour) was received <age>
    Then "status/dns" is <state>

    Examples:
      | age                  | state  |
      | 119 minutes ago      | fresh  |
      | 121 minutes ago      | late   |
      | 5 minutes from now   | fresh  |
      | 60 minutes from now  | future |

  Scenario: Fresh delivery doesn't hide that the evidence itself is old
    # Backups are dated by their last success and delivered every hour.
    When "evidence/patching" holds only a report dated 3 days ago, received now
    Then "evidence/patching" is late
    And attention says "Updates: the evidence is old"

  Scenario Outline: A Mamori report is written every 6 hours and dated by when it was made
    Given "mamori-status" also has the host "host-b", received <age>
    Then "status/mamori-status" of "host-b" is <state>

    Examples:
      | age          | state |
      | 11 hours ago | fresh |
      | 13 hours ago | late  |

  Scenario: One host that stops reporting is late on its own
    Given "mamori-status" also has the host "host-b", received 49 hours ago
    Then "status/mamori-status" of "host-b" is late
    And "status/mamori-status" of "host-a" is fresh

  Scenario: A missing category warns until it is no longer expected
    When "status/calendar.json" is deleted
    Then attention says "Deadlines: the evidence is missing"
    When "status/calendar" is set to 0 hours in the settings
    Then nothing needs attention

  Scenario: Exported history that nobody writes any more is shown without a warning
    When "evidence/scope" holds only a report dated 90 days ago, received now
    And "evidence/mamori-status-host-a" holds only a report dated 90 days ago, received now
    Then nothing needs attention
    And the findings list the categories "mamori-status-host-a" and "scope"

  Scenario: An evidence category that disappears is missed, also after a restart
    Given evidence of the category "backup-files" was read once
    When the category "backup-files" disappears and Yagura restarts
    Then attention says "Backup: files: the evidence is missing"
