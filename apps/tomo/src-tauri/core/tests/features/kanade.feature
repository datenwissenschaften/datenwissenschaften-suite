Feature: Kanade switches the sound output and keeps the microphone
  Ctrl+Alt+F11 goes to the next configured output that is connected.

  Scenario Outline: The next output
    Given the outputs "<outputs>" are configured and "<connected>" are connected
    When the current output is "<current>"
    Then the next output is "<next>"

    Examples:
      | outputs     | connected | current | next   |
      | A, B        | A, B      | A       | B      |
      | A, B        | A, B      | B       | A      |
      | A, B        | A, B      | X       | A      |
      | A, B, C     | A, C      | A       | C      |
      | A, B        | B         | B       | B      |

  Scenario: No configured output is connected
    Given the outputs "A, B" are configured and "C" are connected
    When the current output is "C"
    Then there is no next output

  Scenario Outline: Device names are cleaned of the port number
    Then the device "<raw>" is called "<clean>"

    Examples:
      | raw                          | clean                       |
      | Microphone (2- Shure MV7)    | Microphone (Shure MV7)      |
      | Speakers (Sound Blaster G3)  | Speakers (Sound Blaster G3) |
      | Lautsprecher (12- USB Audio) | Lautsprecher (USB Audio)    |
      | Odd (x- name)                | Odd (x- name)               |

  Scenario: The config file is read as Kanade wrote it, with defaults for missing keys
    Given the Kanade config:
      """
      {"microphone": "Microphone (3- Shure MV7)"}
      """
    Then the configured outputs are "Speakers (Sound Blaster G3), Headphones (Realtek(R) Audio)"
    And the configured microphone is "Microphone (Shure MV7)"

  Scenario: A broken config uses the defaults
    Given the Kanade config:
      """
      {"outputs": [
      """
    Then the configured microphone is "Microphone (Shure MV7)"
