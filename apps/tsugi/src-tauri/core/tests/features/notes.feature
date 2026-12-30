Feature: Quick notes from Flow Launcher, worded by Claude

  Background:
    Given today is 2027-01-04

  Scenario: Typing writes nothing
    When Flow Launcher asks for "call the tax office"
    Then it offers "call the tax office"
    And the folder is empty

  Scenario: Enter saves my words at once
    When I press Enter on "call the tax office"
    Then "call the tax office" is in inbox
    And its file says "source: draft"

  Scenario Outline: What Flow Launcher sends is only text
    When Flow Launcher sends <request>
    Then it gets an answer in JSON
    And the folder is empty

    Examples:
      | request                                 |
      | {"method":"query","parameters":[""]}    |
      | {"method":"add","parameters":["  "]}    |
      | {"method":"add","parameters":[]}        |
      | {"method":"delete","parameters":["x"]}  |
      | {broken                                 |

  Scenario: No folder yet
    Given no folder is chosen
    When Flow Launcher asks for "call the tax office"
    Then it says to choose a folder

  Scenario: Claude words the note
    When I press Enter on "steuer anrufen bis freitag"
    And Claude answers {"title":"Finanzamt anrufen","who":"me","area":"private","due":"2027-01-08","waiting_for":null,"risky":false}
    Then "Finanzamt anrufen" is in ready
    And its file says "due: 2027-01-08"
    And its file says "original: steuer anrufen bis freitag"
    And its file says "source: note"

  Scenario: Risky work for Claude needs my OK
    When I press Enter on "alte backups löschen, claude"
    And Claude answers {"title":"Alte Backups löschen","who":"claude","area":"server","due":null,"waiting_for":null,"risky":true}
    Then "Alte Backups löschen" is in ready
    And its file says "approval: needed"

  Scenario Outline: An unusable answer leaves my words alone
    When I press Enter on "call the tax office"
    And Claude answers <answer>
    Then "call the tax office" is in inbox
    And its file says "source: draft"

    Examples:
      | answer                                                                                         |
      | {"title":"","who":"me","area":"private","due":null,"waiting_for":null,"risky":false}           |
      | {"title":"x","who":"boss","area":"private","due":null,"waiting_for":null,"risky":false}        |
      | {"title":"x","who":"me","area":"private","due":"friday","waiting_for":null,"risky":false}      |
      | {}                                                                                             |

  Scenario: I changed the note while Claude was thinking
    When I press Enter on "call the tax office"
    And its file is changed to say "title: My own words" while Claude thinks
    Then "My own words" is in inbox

  Scenario: A note that names a client stays on this computer
    Given "Example Corp" is a client
    When I press Enter on "send the EXAMPLE CORP offer"
    And I press Enter on "buy milk"
    Then only "buy milk" goes to Claude
