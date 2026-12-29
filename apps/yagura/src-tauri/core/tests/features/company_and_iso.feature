Feature: The company's own things, ISO statements and German texts

  Background:
    Given every category has fresh evidence with nothing to worry about

  Scenario: Servers and deadlines show only the company's
    When the company is "HOST-A, company.example, *.company.example"
    Then the shown servers are "host-a"
    And the shown monitors are "Website"
    And the shown deadlines are "www.company.example, Internal audit, company.example"
    When the company is "other.example, host-b"
    Then the shown servers are "host-b"
    And the shown deadlines are "Internal audit"

  Scenario: Alerts and evidence show only the company's
    Given 1 alert of rule "100" on "host-a", 2 hours ago
    And 1 alert of rule "100" on "host-b", 1 hour ago
    And "mamori-status" also has the host "host-b", received 90 hours ago
    And the backup "private" failed and its restore test failed
    When the company is "host-a"
    Then the alerts are "100 host-a 1"
    And "evidence/backup-private" is not listed
    And "status/dns" is not listed
    And attention says only "Synthetic rule 100 on host-a"

  Scenario: An address is one line, whatever is monitored there
    Given these monitors:
      | Website | www.company.example | up     | 99.9 |
      | Root    | company.example     | up     | 99.5 |
      | API     | api.company.example | up     | 98.0 |
      | Search  | api.company.example | down   | 97.0 |
      | Backup  |                     | up     | 45.2 |
      | Old     | old.company.example | paused | 90.0 |
    Then the shown addresses are "company.example up 99.5, api.company.example down 97, old.company.example paused 90"
    And the shown checks are "Backup"

  Scenario: A domain alone does not include its subdomains, and similar names are not the company's
    When the company is "company.example, pany.example, *.pany.example"
    Then the shown monitors are ""

  Scenario: Findings count only the company's targets, under the name people know
    Given trivy found these targets today:
      | registry.example/app:1.2 | 1 critical | 4 high |
      | 192.0.2.1                | 2 critical | 0 high |
      | registry.example/web:3   | 7 critical | 5 high |
    When the company is "registry.example/app, 192.0.2.1=host-a"
    Then the shown targets are "host-a, registry.example/app:1.2"
    And the findings list "trivy" with 3 critical

  Scenario Outline: A backup statement says what the evidence shows
    Given the backup "vaultwarden" <run> and its restore test <test>
    When the scope is "backup-vaultwarden"
    Then the ISO statement on "A.8.13" is <verdict>: "<text>"

    Examples:
      | run       | test            | verdict | text |
      | succeeded | succeeded       | ok      | Backup: password manager: the last run was successful (evidence of 2026-12-28). The last restore test was successful. |
      | failed    | succeeded       | warn    | Backup: password manager: the last run failed (evidence of 2026-12-28). The last restore test was successful. |
      | succeeded | is not recorded | warn    | Backup: password manager: the last run was successful (evidence of 2026-12-28). No restore test is recorded. |

  Scenario: Without evidence a statement claims nothing
    When the scope is "tablet-a"
    Then the ISO statement on "A.8.13" is unknown: "There is no evidence for this yet."
    And the ISO statement on "A.8.8" is unknown: "There is no evidence for this yet."
    And the ISO statement on "4.3" is warn: "There is no technical evidence for: tablet-a."

  Scenario: Old evidence is no proof
    Given trivy found these targets 7 days ago:
      | registry.example/app:1.2 | 0 critical | 0 high |
    When the scope is "registry.example/app"
    And "evidence/trivy" is set to 24 hours in the settings
    And "evidence/trivy/2026-12-28.json" is deleted
    Then the ISO statement on "A.8.8" is unknown: "registry.example/app:1.2: 0 critical and 0 high. The evidence is not current."

  Scenario: Alerts not reviewed yet are said so
    Given a level 10 alert of rule "100" arrives
    When the scope is "host-a"
    Then the ISO statement on "A.8.15, A.8.16" is warn: "Connected to monitoring: host-a. Kinds of alerts from level 10 in the last 7 days: 1, not reviewed yet: 1."
    When I mark "100" on "host-a" seen
    Then the ISO statement on "A.8.15, A.8.16" is ok: "Connected to monitoring: host-a. Kinds of alerts from level 10 in the last 7 days: 1, not reviewed yet: 0."

  Scenario: A text is translated once and shown in German
    When the advisory "Critical flaw in version 7" is published
    Then 1 texts are still to be translated
    When the answer for "Critical flaw in version 7" is "Kritische Lücke in Version 7"
    Then the advisory reads "Kritische Lücke in Version 7"
    And 0 texts are still to be translated

  Scenario: A translation that changes a number is not used
    When the advisory "Critical flaw in version 7" is published
    And the answer for "Critical flaw in version 7" is "Kritische Lücke in Version 8"
    Then the advisory reads "Critical flaw in version 7"

  Scenario: Only public wording is sent for translation
    When a level 10 alert of rule "100" arrives
    Then nothing sent for translation holds "host-a"
    And nothing sent for translation holds "invented log line"

  Scenario: Every deadline and statement leads to its evidence
    Given the evidence for "Internal audit" is the folder "evidence"
    And the evidence for "security.txt" is "https://www.company.example/.well-known/security.txt"
    When the scope is "registry.example/app, host-a"
    Then the evidence for "Internal audit" opens "folder evidence"
    And the evidence for "security.txt" opens "https://www.company.example/.well-known/security.txt"
    And the evidence for "company.example" opens "file status/calendar.json"
    And the evidence for "evidence/trivy" opens "file evidence/trivy/2026-12-28.json"
    And the ISO statement on "9.2, 9.3" rests on "Internal audit"

  Scenario Outline: A link never opens a file, a program or a plain http page
    Given the evidence for "Internal audit" is "<place>"
    Then the evidence for "Internal audit" opens "nothing"
    And the evidence for "evidence/../../secret" opens "nothing"

    Examples:
      | place                       |
      | C:/Windows/System32/cmd.exe |
      | http://www.company.example  |
      | relative/folder             |
