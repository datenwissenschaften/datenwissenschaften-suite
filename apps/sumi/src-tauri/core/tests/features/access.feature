Feature: File access guard
  The window may only touch files in the open project, plus Markdown files the
  user opened on their own.

  Scenario: Files inside the project may be read and written
    Given the open project root is "Book"
    Then "Book/chapters/01.md" may be edited
    And "Book/chapters/01.md" may be managed

  Scenario: Paths that climb out of the project are refused
    Given the open project root is "Book"
    Then "Book/../secret.txt" may not be edited
    And "Other/notes.md" may not be edited

  Scenario: A loose Markdown file may be edited but not managed
    Given no project is open
    And the user opened "Downloads/notes.md"
    Then "Downloads/notes.md" may be edited
    And "Downloads/notes.md" may not be managed
    And "Downloads/other.md" may not be edited

  Scenario: Opening another project forgets loose files
    Given no project is open
    And the user opened "Downloads/notes.md"
    When the open project root becomes "Book"
    Then "Downloads/notes.md" may not be edited
