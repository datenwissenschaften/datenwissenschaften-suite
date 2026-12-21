Feature: Shizuka turns the workload into a tier
  The score is demand (CPU load) plus the learned noise tolerance. Below 1 is Quiet,
  below 2 Balanced, from 2 Performance.

  Scenario Outline: CPU load picks the tier
    When the CPU load is <fast> % over 8 s and <slow> % over 90 s
    Then the wanted tier is "<tier>"

    Examples:
      | fast | slow | tier        |
      | 10   | 8    | quiet       |
      | 60   | 20   | balanced    |
      | 90   | 70   | performance |

  Scenario: A full-screen game counts as heavy load
    When the CPU load is 5 % over 8 s and 5 % over 90 s while a game runs full screen
    Then the demand is at least 2.0

  Scenario Outline: Nights are from 22:00 to 07:00
    Then the hour <hour> is "<band>"

    Examples:
      | hour | band  |
      | 6    | night |
      | 7    | day   |
      | 21   | day   |
      | 22   | night |
