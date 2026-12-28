Feature: ISMS handbook and local settings

  Background:
    Given every category has fresh evidence with nothing to worry about

  Scenario Outline: The handbook is shown only when it is whole and up to date
    Given the handbook PDF <state>
    Then the handbook says "<message>"

    Examples:
      | state                                       | message                                 |
      | is whole and newer than its sources         |                                         |
      | is older only than what its build wrote     |                                         |
      | is only half written                        | not a complete PDF                      |
      | is missing                                  | can't be read                           |
      | is older than the source "policy/access.md" | access.md                               |
      | has sources that are missing                | source folder                           |
      | could not be rebuilt                        | the last build failed: synthetic reason |

  Scenario: Settings survive a restart
    When I set the scope to "host-a, Vault" and "status/dns" to 6 hours
    And Yagura restarts
    Then the scope is still "host-a, Vault" and "status/dns" is expected every 6 hours

  Scenario: A broken settings file is set aside and reported
    Given the settings file is broken
    When Yagura restarts
    Then Yagura starts with default settings and says the file is broken

  Scenario Outline: Settings that can't work are refused
    When I set <setting>
    Then the settings are refused: "<why>"

    Examples:
      | setting                                             | why                |
      | the folder to one that doesn't exist                | not a folder       |
      | the folder to the one that holds Yagura's own files | Yagura's own files |
      | the handbook to a file that is no PDF               | .pdf               |
      | "status/dns" to 9000 hours                          | hours              |
