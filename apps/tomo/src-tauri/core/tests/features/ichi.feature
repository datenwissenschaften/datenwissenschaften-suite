Feature: Ichi picks the display a window belongs on
  Each rule names an executable and a display (portrait, primary, laptop, left or right).

  Background:
    Given the displays
      | name   | left  | top  | width | height | primary |
      | laptop | -2560 | 0    | 2560  | 1600   | no      |
      | main   | 0     | 0    | 2560  | 1440   | yes     |
      | tall   | 2560  | -560 | 1440  | 2560   | no      |

  Scenario Outline: Each selector finds its display
    Then "<selector>" is the display "<name>"

    Examples:
      | selector | name   |
      | portrait | tall   |
      | primary  | main   |
      | laptop   | laptop |
      | left     | laptop |
      | right    | tall   |

  Scenario: An unknown selector finds nothing
    Then "middle" is no display

  Scenario: "laptop" needs exactly one other landscape display
    Given the displays
      | name | left | top | width | height | primary |
      | a    | 0    | 0   | 1920  | 1080   | yes     |
      | b    | 1920 | 0   | 1920  | 1080   | no      |
      | c    | 3840 | 0   | 1920  | 1080   | no      |
    Then "laptop" is no display
    And "portrait" is no display

  Scenario: Rules match the executable regardless of case
    Given the Ichi rules:
      """
      [{"exe": "Mailspring.exe", "display": "portrait", "maximize": true},
       {"exe": "fastmail.exe", "display": "left"}]
      """
    Then "mailspring.exe" goes to "portrait" maximized
    And "fastmail.exe" goes to "left" as it is
    And "notepad.exe" has no rule

  Scenario: Broken rules place nothing
    Given the Ichi rules:
      """
      [{"exe": 
      """
    Then "mailspring.exe" has no rule
