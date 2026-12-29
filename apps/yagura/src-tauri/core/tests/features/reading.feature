Feature: Reading the evidence folder
  Collectors write JSON files, a sync client delivers them, Yagura only reads. Everything in the folder is
  untrusted: a bad file shows as unreadable and never hides the others.

  Background:
    Given every category has fresh evidence with nothing to worry about

  Scenario Outline: A bad file is unreadable, the others still show
    When "status/dns.json" <problem>
    Then "status/dns" is unreadable: "<message>"
    And attention says "Name resolution (DNS): the evidence can't be read"
    And 2 hosts are shown

    Examples:
      | problem                                       | message            |
      | is only half written                          | EOF                |
      | has the format version 2                      | format version 2   |
      | says "queries" is "many"                      | invalid type       |
      | says it belongs to category "tools"           | another category   |
      | says it was received at "yesterday"           | not an ISO 8601    |
      | is larger than 2 MB                           | larger than        |

  Scenario: A bad old day doesn't hide the newest evidence of its category
    When "evidence/trivy/2026-01-05.json" is only half written
    Then attention says "Container images (Trivy): the evidence can't be read"
    And the findings list "trivy" with 0 critical

  Scenario: Unknown fields, categories and files are ignored, and nothing in the folder changes
    Given the folder also holds unknown fields, an unknown category, a conflicted copy and a file still being uploaded
    When Yagura reads the folder
    Then nothing needs attention
    And the folder is exactly as before

  Scenario: An old CISO Assistant file and its interval are ignored
    Given the folder still holds "status/ciso.json" from 90 days ago
    And "status/ciso" is set to 12 hours in the settings
    Then nothing needs attention
    And "status/ciso" is not listed
    When "status/ciso.json" is deleted
    Then nothing needs attention
    And "status/ciso" is not listed

  Scenario: The next refresh sees a changed file
    Given Yagura has read the folder
    When the host "host-a" goes down
    Then attention says "host-a is down"

  Scenario: A folder that is gone is one warning, never all fine
    When the folder is removed
    Then attention says only "The evidence folder can't be read"

  Scenario Outline: Only plain https links open
    When evidence links to "<link>"
    Then the link <result>

    Examples:
      | link                                  | result     |
      | https://advisories.example/1?a=b      | opens      |
      | http://advisories.example/1           | is refused |
      | javascript:alert(1)                   | is refused |
      | file:///C:/Windows/System32/calc.exe  | is refused |
      | https://bank.example@evil.example/    | is refused |
