Feature: Findings and the certification scope

  Background:
    Given every category has fresh evidence with nothing to worry about

  Scenario: Findings show the latest scan, its history and the worst targets first
    Given trivy found these targets 7 days ago:
      | app | 9 critical | 9 high |
    And trivy found these targets today:
      | web | 0 critical | 5 high |
      | app | 1 critical | 0 high |
      | db  | 1 critical | 2 high |
    Then the worst targets are "db, app, web"
    And the findings list "trivy" with 2 critical
    And the history of "trivy" is "2, 9" critical

  Scenario: The ISO screen shows only what is in scope and names what it can't find
    Given trivy found these targets today:
      | registry.example/app:1.2 | 1 critical | 0 high |
      | registry.example/web:3   | 0 critical | 5 high |
    And a level 10 alert of rule "100" arrives
    When the scope is "HOST-A, Vault, registry.example/app, www.company.example, tablet-a"
    Then the ISO screen has the hosts "host-a"
    And the ISO screen has the monitors "Website, Vault"
    And the ISO screen has the targets "registry.example/app:1.2"
    And the ISO screen has the deadlines "www.company.example, Internal audit"
    And the ISO screen has the alerts "host-a"
    And no evidence mentions "tablet-a"
