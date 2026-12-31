Feature: Files named in the notes can be opened

  The todos lie in "todos". Beside it are the folders "Business" and "Private".

  Background:
    Given there is a file "Business/ISMS/Decisions.md"
    And there is a file "Private/Invoice.pdf"
    And there is a file "todos/setup.ps1"

  Scenario Outline: A name in backticks leads to its file
    When the notes say "<notes>"
    Then they lead to <files>

    Examples:
      | notes                                             | files                                          |
      | List in `ISMS\Decisions.md`.                      | Business/ISMS/Decisions.md                     |
      | See `ISMS/Decisions.md` and `Private\Invoice.pdf` | Business/ISMS/Decisions.md Private/Invoice.pdf |
      | See `setup.ps1`, again `setup.ps1`                | todos/setup.ps1                                |
      | Everything in `Business\ISMS`                     | Business/ISMS                                  |
      | ISMS\Decisions.md without backticks               | nothing                                        |
      | See `ISMS\Missing.md`                             | nothing                                        |
      | See `/root` and `ISMS`                            | nothing                                        |

  Scenario: A full path leads to its file
    When the notes name the full path of "Private/Invoice.pdf"
    Then they lead to Private/Invoice.pdf

  Scenario Outline: What could reach beyond the files is no link
    When the notes say "<notes>"
    Then they lead to nothing

    Examples:
      | notes                                 |
      | `\\server\share\Decisions.md`         |
      | `//server/share/Decisions.md`         |
      | `\\?\C:\Windows`                      |
      | `ISMS\..\ISMS\Decisions.md`           |
      | `ISMS\Decisions.md::$DATA`            |
      | `file:///C:/Windows`                  |

  Scenario Outline: Only documents open, everything else is shown in its folder
    Then "<file>" is <done>

    Examples:
      | file         | done   |
      | Decisions.md | opened |
      | Invoice.PDF  | opened |
      | setup.ps1    | shown  |
      | tool.exe     | shown  |
      | page.html    | shown  |
      | link.lnk     | shown  |
      | Makefile     | shown  |
