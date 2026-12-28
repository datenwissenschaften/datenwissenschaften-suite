Feature: Changes made outside Sumi
  Another program, a sync service or Claude may change a file that is open in Sumi.

  Scenario: A Markdown file opened on its own is watched
    Given a file "TODO.md"
    When I watch "TODO.md"
    And another program writes "TODO.md"
    Then the change of "TODO.md" is reported

  Scenario: Programs that save through a temporary file are noticed too
    Given a file "TODO.md"
    When I watch "TODO.md"
    And another program replaces "TODO.md"
    Then the change of "TODO.md" is reported

  Scenario: Neighbours of a file opened on its own are not reported
    Given a file "TODO.md"
    When I watch "TODO.md"
    And another program writes "other.md"
    And another program writes "TODO.md"
    Then only the change of "TODO.md" is reported

  Scenario: Every file of the open folder is watched
    Given a file "Book/chapters/ch1.md"
    When I watch "Book"
    And another program writes "Book/chapters/ch1.md"
    Then the change of "Book/chapters/ch1.md" is reported

  Scenario: Version control's own files are not reported
    Given a file "Book/ch1.md"
    And a file "Book/.git/index"
    When I watch "Book"
    And another program writes "Book/.git/index"
    And another program writes "Book/ch1.md"
    Then only the change of "Book/ch1.md" is reported
