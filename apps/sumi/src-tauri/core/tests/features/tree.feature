Feature: Project tree
  The sidebar lists folders first, then files, in natural order, without tool clutter.

  Scenario: Folders come first and numbers sort naturally
    Given a project folder "Book" containing "ch10.md, ch2.md, Ch1.md, figures/a.png, .git/config, node_modules/x/y.js"
    When I read the tree of "Book"
    Then the top level of the tree is "figures, Ch1.md, ch2.md, ch10.md"
    And "figures" contains "a.png"
