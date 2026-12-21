Feature: Shizuka knows whether I hear it through headphones
  The built-in jack reports "headphones" for anything plugged in, so it is assumed to be a
  speaker until I say otherwise. USB and Bluetooth headsets report reliably.

  Scenario Outline: The output is guessed from its name and form factor
    Then "<name>" with form factor <form> counts as <kind>

    Examples:
      | name                                       | form | kind       |
      | Headphones (Realtek(R) Audio)              | 3    | speaker    |
      | Headphones (Shure MV7)                     | 3    | headphones |
      | WH-1000XM5                                 | 5    | headphones |
      | Galaxy Buds2 Pro                           | 1    | headphones |
      | Speakers (Realtek(R) Audio)                | 1    | speaker    |
      | VG27A (HD Audio Driver for Display Audio)  | 9    | speaker    |

  Scenario: What I said about an output wins over the guess
    Given I said "Headphones (Realtek(R) Audio)" is "headphones"
    Then "Headphones (Realtek(R) Audio)" with form factor 3 counts as headphones, not guessed

  Scenario: Sound on speakers is "music", a short silence keeps it
    When the speaker peak is 0.05
    Then the audio situation is "music"
    When the speaker peak is 0.0
    Then the audio situation is "music"
    When the speaker peak is 0.0 for 10 polls
    Then the audio situation is "silent"
