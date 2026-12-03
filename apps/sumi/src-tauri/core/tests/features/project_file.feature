Feature: Project files
  A folder becomes a Writer project when it holds a .dwriter file. Opening that
  file opens the folder, and the project file remembers the last session.

  Scenario: Creating a project writes a project file named after the folder
    Given an empty folder "Thesis"
    When I create a project in "Thesis"
    Then "Thesis/Thesis.dwriter" exists
    And the project file "Thesis/Thesis.dwriter" has format version 1

  Scenario: Creating a project keeps an existing project file
    Given a project folder "Book" with project file "Book.dwriter" containing:
      """
      { "writer": 1, "buildCommand": "make pdf" }
      """
    When I create a project in "Book"
    Then the created project file is "Book/Book.dwriter"
    And the project file "Book/Book.dwriter" has build command "make pdf"

  Scenario: The session is stored relative to the project root
    Given a project folder "Book" with project file "Book.dwriter"
    When I save the session of "Book/Book.dwriter" with open files "chapters/01.md, intro.md" and active "intro.md"
    Then the project file "Book/Book.dwriter" lists open files "chapters/01.md, intro.md" and active "intro.md"
    And the session of "Book/Book.dwriter" has open files "chapters/01.md, intro.md" and active "intro.md"

  Scenario: Files outside the project are not stored in the session
    Given a project folder "Book" with project file "Book.dwriter"
    When I save the session of "Book/Book.dwriter" with open files "intro.md, ../elsewhere.md" and active "../elsewhere.md"
    Then the project file "Book/Book.dwriter" lists open files "intro.md" and no active file

  Scenario: Saving an unchanged session does not rewrite the file
    Given a project folder "Book" with project file "Book.dwriter"
    And I save the session of "Book/Book.dwriter" with open files "intro.md" and active "intro.md"
    When I save the session of "Book/Book.dwriter" with open files "intro.md" and active "intro.md"
    Then the last save reported no change

  Scenario: Keys Writer does not know survive a rewrite
    Given a project folder "Book" with project file "Book.dwriter" containing:
      """
      { "writer": 1, "author": "Martin" }
      """
    When I save the session of "Book/Book.dwriter" with open files "intro.md" and active "intro.md"
    Then the project file "Book/Book.dwriter" still has key "author" with value "Martin"

  Scenario: A broken project file is reported with its name
    Given a project folder "Book" with project file "Book.dwriter" containing:
      """
      { not json
      """
    When I read the project file "Book/Book.dwriter"
    Then reading fails with a message that mentions "Book.dwriter"
