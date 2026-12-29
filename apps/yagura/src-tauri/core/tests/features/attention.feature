Feature: Needs attention
  The tray dot is lit while this list has an entry.

  Background:
    Given every category has fresh evidence with nothing to worry about

  Scenario Outline: What needs attention
    When <cause>
    Then attention says only "<text>"

    Examples:
      | cause                                              | text                                  |
      | a level 10 alert of rule "100" arrives             | Synthetic rule 100                    |
      | trivy finds 2 critical weaknesses                  | Container images (Trivy): 2 critical  |
      | the certificate ends in 30 days                    | www.company.example: Certificate in 30 days |
      | the certificate ended yesterday                    | www.company.example: Certificate overdue |
      | the certificate can't be checked                   | www.company.example: Certificate can't be checked |
      | the monitor "Website" goes down                    | Website is down                       |
      | the tool "Register" goes down                      | Register is down                      |
      | "host-a" has 2 security updates                    | host-a: 2 security updates            |
      | "host-a" waits for a reboot                        | host-a needs a reboot                 |

  Scenario Outline: A critical finding says how many have a fix, and nothing when that is unknown
    When trivy finds 2 critical weaknesses, <fixable> of them with a fix
    Then the attention detail is "<detail>"

    Examples:
      | fixable | detail       |
      | 1       | 1 with a fix |
      | unknown |              |

  Scenario Outline: What doesn't
    When <cause>
    Then nothing needs attention

    Examples:
      | cause                                  |
      | a level 9 alert of rule "100" arrives  |
      | the certificate ends in 31 days        |
      | trivy finds 2 critical weaknesses, 0 of them with a fix |

  Scenario: An advisory is new until it is marked seen
    When the advisory "Advisory 1" is published
    Then attention says only "1 new advisory"
    When the advisories are marked seen
    Then nothing needs attention
    When the advisory "Advisory 2" is published
    Then attention says only "1 new advisory"

  Scenario: The sample folder fills every screen
    Given the sample folder
    Then only "status/tools" is unreadable
    And every screen has rows
