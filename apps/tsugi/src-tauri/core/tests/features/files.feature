Feature: The files, which people and Claude edit too

  Background:
    Given today is 2027-01-04

  Scenario: Claude changed the todo in the meantime
    Given "Contract" is in ready
    And I opened "Contract"
    And its file is changed to say "waiting_for: the lawyer"
    When I save what I opened with the note "mine"
    Then it is refused with the version that says "the lawyer"
    And its file says "waiting_for: the lawyer"
    And its file does not say "mine"

  Scenario: A change in the file is logged as such
    Given "Contract" is in ready
    When its file is changed to say "column: done"
    And the board is read
    Then the log's last line is "file: ready to done"
    And its file says "done: 2027-01-04"

  Scenario Outline: A broken file is shown and never written
    Given a file "broken.md" with <content>
    When the board is read
    Then "broken.md" is shown as broken
    And saving "broken" is refused
    And "broken.md" is unchanged

    Examples:
      | content                 |
      | no front matter         |
      | an unknown column       |
      | a nested value          |
      | a title given twice     |
      | bytes that are not text |

  Scenario Outline: Any title survives the file
    When I add "<title>" to ready
    Then a todo with exactly that title is in ready

    Examples:
      | title                      |
      | server: service fails      |
      | - not a list               |
      | #12 is no comment          |
      | see issue #12              |
      | 'single' and \double\      |
      | {braces} [brackets] & more |
      | true                       |
      | 次 and 🙂                  |
      | ends with a colon:         |

  Scenario: Windows line ends, quotes and unknown keys
    Given a file written by hand on Windows with quotes and the key "mood: calm"
    When I move "It's: quoted" to today
    Then "It's: quoted" is in today
    And its file says "mood: calm"
    And its notes are still there

  Scenario: Only todos of the folder are written
    When I save a todo under the name "..\outside"
    Then it is refused
    And nothing was written outside the folder

  Scenario: Other files are left alone
    Given a file "CLAUDE.md" with no front matter
    And a file "list.txt" with no front matter
    When the board is read
    Then nothing is shown as broken
