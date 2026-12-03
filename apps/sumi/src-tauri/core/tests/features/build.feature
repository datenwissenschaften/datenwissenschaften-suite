Feature: Choosing the build
  One button builds the project. Writer picks the build in order of preference.

  Scenario Outline: The build is chosen in order of preference
    Given a project folder "Book" containing "<files>"
    And the custom build command is "<custom>"
    When the build of "Book" is detected
    Then the build label is "<label>"

    Examples:
      | files                        | custom   | label                    |
      | build.ps1, build.cmd         |          | build.ps1                |
      | build.cmd, defaults.yaml     |          | build.cmd                |
      | build.sh                     |          | build.sh                 |
      | defaults.yaml, filters/x.lua |          | pandoc -d defaults.yaml  |
      | build.ps1                    | make all | Custom command           |

  Scenario: A Makefile is used only when make is installed
    Given a project folder "Book" containing "Makefile"
    When the build of "Book" is detected without make
    Then there is no detected build

  Scenario: Filters and templates are listed
    Given a project folder "Book" containing "filters/fix.lua, templates/eisvogel.latex, defaults.yaml"
    When the build of "Book" is detected
    Then the filters are "fix.lua"
    And the templates are "eisvogel.latex"

  Scenario: Custom commands get the file, name and root filled in
    Given a project folder "Book" containing "ch/01-intro.md"
    And the custom build command is "pandoc {file} -o out/{name}.pdf"
    When the build of "Book" is detected
    And I ask how to build "Book/ch/01-intro.md"
    Then the shell command is: pandoc "{root}\ch\01-intro.md" -o out/01-intro.pdf

  Scenario: A PowerShell build script runs without a profile
    Given a project folder "Book" containing "build.ps1"
    When the build of "Book" is detected
    And I ask how to build nothing in particular
    Then the program is "powershell.exe" with arguments "-NoProfile, -ExecutionPolicy, Bypass, -File, {root}\build.ps1"

  Scenario: Without a build, the current file is rendered to output
    Given a project folder "Book" containing "ch/01-intro.md"
    When the build of "Book" is detected
    And I ask how to build "Book/ch/01-intro.md"
    Then the program is "pandoc" with arguments "{root}\ch\01-intro.md, --resource-path, {root}\ch;{root}, -o, {root}\output\01-intro.pdf"
    And the output folder to create is "{root}\output"

  Scenario: Without a build or an open file there is nothing to build
    Given a project folder "Book" containing "notes.txt"
    When the build of "Book" is detected
    And I ask how to build nothing in particular
    Then there is nothing to build
