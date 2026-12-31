Feature: Experience for finished quests

  Background:
    Given today is 2027-01-04

  Scenario Outline: A finished quest gives experience by its size
    Given "Tax return" of size <size> is in ready
    When I move "Tax return" to done
    Then I have <xp> XP
    And its file says "xp: <xp>"

    Examples:
      | size   | xp |
      | small  | 10 |
      | medium | 30 |
      | large  | 80 |

  Scenario: A quest without a size counts as medium
    Given "Tax return" is in ready
    When I move "Tax return" to done
    Then I have 30 XP

  Scenario Outline: Who did it earns it
    Given "Clean up" for <who> is in ready
    When I move "Clean up" to done
    Then I have <mine> XP
    And Claude has <claudes> XP

    Examples:
      | who      | mine | claudes |
      | me       | 30   | 0       |
      | claude   | 0    | 30      |
      | together | 30   | 30      |

  Scenario: Claude finishes a quest in its file
    Given "Clean up" for claude is in doing
    When its file is changed to say "column: done"
    And the board is read
    Then Claude has 30 XP

  Scenario: What was done before the quest log gives nothing
    Given "Old" was done on 2026-12-29
    When the board is read
    Then I have 0 XP

  Scenario: What left the board after a week still counts
    Given "Tax return" is in ready
    When I move "Tax return" to done
    And 30 days pass
    Then the board does not show "Tax return"
    And I have 30 XP

  Scenario: A rejected proposal gives nothing
    Given "Buy a printer" is in inbox
    When I reject "Buy a printer"
    Then I have 0 XP

  Scenario: A quest that is opened again takes its experience back
    Given "Tax return" is in ready
    When I move "Tax return" to done
    And I move "Tax return" to ready
    Then I have 0 XP
    And its file does not say "xp"

  Scenario: Nobody writes more experience into a file than a large quest gives
    Given "Tax return" is in ready
    When I move "Tax return" to done
    And its file is changed to say "xp: 9999"
    Then I have 80 XP

  Scenario Outline: Levels
    Then <xp> XP are level <level>, with <in> of <needed> XP towards the next

    Examples:
      | xp   | level | in  | needed |
      | 0    | 1     | 0   | 100    |
      | 99   | 1     | 99  | 100    |
      | 100  | 2     | 0   | 200    |
      | 299  | 2     | 199 | 200    |
      | 300  | 3     | 0   | 300    |
      | 1000 | 5     | 0   | 500    |

  Scenario: Each area has a level of its own
    Given I finished 4 medium quests for the server
    Then my level for the server is 2
    And my level for the company is 1

  Scenario Outline: Weeks in a row
    Given I finished quests on <days>
    Then I have <weeks> weeks in a row

    Examples:
      | days                             | weeks |
      | 2027-01-04                       | 1     |
      | 2027-01-03                       | 1     |
      | 2026-12-27                       | 0     |
      | 2027-01-04 2027-01-01 2026-12-22 | 3     |
      | 2027-01-04 2026-12-22            | 1     |

  Scenario: Claude's work keeps no week of mine
    Given "Clean up" for claude is in ready
    When I move "Clean up" to done
    Then I have 0 weeks in a row

  Scenario Outline: Claude proposes the size of a note
    When I press Enter on "call the tax office"
    And Claude answers {"title":"Call the tax office","who":"me","area":"private","due":null,"waiting_for":null,"risky":false,"size":"<size>"}
    Then its file says "size: <size>"

    Examples:
      | size  |
      | small |
      | large |
