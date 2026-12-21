Feature: Data file
  All of Toki's data lives in one SQLite file whose location is a setting. It is
  created on first start, its format version is checked on every open, and it
  uses the plain rollback journal so a sync folder only ever sees one file.

  Scenario: The data file is created on first start
    Given there is no file "Toki/toki.sqlite"
    When Toki opens the data file "Toki/toki.sqlite"
    Then "Toki/toki.sqlite" exists
    And the data file has format version 1
    And the data file uses journal mode "delete"

  Scenario: Data survives closing and opening again
    Given Toki opened the data file "toki.sqlite"
    And a customer "Example Customer AG"
    When Toki opens the data file "toki.sqlite" again
    Then there is a customer "Example Customer AG"

  Scenario: A data file from a newer Toki is refused
    Given a data file "toki.sqlite" with format version 2
    When Toki opens the data file "toki.sqlite"
    Then opening fails with a message that mentions "newer Toki"

  Scenario: Another program's SQLite file is refused
    Given an SQLite file "other.sqlite" with a table "notes"
    When Toki opens the data file "other.sqlite"
    Then opening fails with a message that mentions "not a Toki data file"

  Scenario: A file that is not SQLite is refused with its name
    Given a text file "notes.sqlite"
    When Toki opens the data file "notes.sqlite"
    Then opening fails with a message that mentions "notes.sqlite"

  Scenario: Moving the data file takes the data along
    Given Toki opened the data file "toki.sqlite"
    And a customer "Example Customer AG"
    When the data file is moved to "Sync/toki.sqlite"
    And Toki opens the data file "Sync/toki.sqlite"
    Then there is a customer "Example Customer AG"

  Scenario: Moving the data file never overwrites another one
    Given Toki opened the data file "toki.sqlite"
    And a text file "Sync/toki.sqlite"
    When the data file is moved to "Sync/toki.sqlite"
    Then moving fails with a message that mentions "already exists"
