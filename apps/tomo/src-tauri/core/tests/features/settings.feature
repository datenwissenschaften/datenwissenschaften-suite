Feature: Tomo starts in test mode
  While the old tools still run, every section is off until it is switched on, so two tools
  never fight over fans, audio defaults or hotkeys.

  Scenario: First start: every section is off
    Given there is no Tomo settings file
    Then the sections "shizuka, kanade, ichi, klaus" are off

  Scenario: Only the switched-on section runs
    Given the Tomo settings:
      """
      {"sections": {"ichi": true}}
      """
    Then the section "ichi" is on
    And the sections "shizuka, kanade, klaus" are off

  Scenario: An unknown key is refused and everything stays off
    Given the Tomo settings:
      """
      {"sections": {"ichi": true, "fans": true}}
      """
    Then the settings are refused with "unknown field `fans`"
    And the sections "shizuka, kanade, ichi, klaus" are off

  Scenario: Switches survive a save and load
    Given there is no Tomo settings file
    When I switch "kanade" on and save
    Then the section "kanade" is on after loading again

  Scenario: Shizuka's settings.json is read as the Python Shizuka wrote it
    Given the Shizuka settings:
      """
      {"mode": "quiet", "ask": false, "outputs": {"Headphones (Realtek(R) Audio)": "speaker", "X": "loud"}}
      """
    Then the Shizuka mode is "quiet"
    And questions are off
    And only "Headphones (Realtek(R) Audio)" is remembered as "speaker"

  Scenario: Unknown Shizuka values fall back like the Python Shizuka
    Given the Shizuka settings:
      """
      {"mode": "turbo"}
      """
    Then the Shizuka mode is "auto"
    And questions are on

  Scenario: The Klaus panel docks at the top, 55 % of the work area high
    Then a work area at 0, 40 sized 2560 x 1400 docks the panel at 0, 40 sized 2560 x 770
