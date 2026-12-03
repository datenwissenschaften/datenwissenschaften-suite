Feature: Opening paths
  Writer opens .dwriter projects, folders and Markdown files, from Explorer, the
  command line, drag and drop and its own dialogs.

  Scenario: A project file opens its folder as a project
    Given a project folder "Book" with project file "Book.dwriter"
    When I classify "Book/Book.dwriter"
    Then it opens as the project rooted at "Book" with project file "Book/Book.dwriter"

  Scenario: A folder that holds a project file opens as that project
    Given a project folder "Book" with project file "Book.dwriter"
    When I classify "Book"
    Then it opens as the project rooted at "Book" with project file "Book/Book.dwriter"

  Scenario: A folder without a project file opens as a plain folder
    Given an empty folder "Notes"
    When I classify "Notes"
    Then it opens as the folder "Notes"

  Scenario Outline: Markdown files open on their own
    Given a file "<file>"
    When I classify "<file>"
    Then it opens as the Markdown file "<file>"

    Examples:
      | file             |
      | notes.md         |
      | README.markdown  |
      | LOUD.MD          |

  Scenario: Other files are refused
    Given a file "photo.png"
    When I classify "photo.png"
    Then it is not opened

  Scenario: Command line paths resolve against the working folder
    Given a file "notes.md"
    And an empty folder "Book"
    When the command line is "Writer.exe notes.md --flag missing.md Book"
    Then the paths to open are "notes.md, Book"

  Scenario: Empty command line arguments are ignored
    When the command line is "Writer.exe" followed by an empty argument
    Then there are no paths to open
